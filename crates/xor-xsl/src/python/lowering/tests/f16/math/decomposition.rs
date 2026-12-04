//! 半精度分解、指数和真实后端格式。
use super::*;

#[test]
fn half_frexp_public_module_uses_i32_shape_and_real_struct_alignment() {
    for (constructor, scalar, size, span) in [
        ("f16", naga::Scalar::F16, None, 8),
        ("vec2h", naga::Scalar::F16, Some(naga::VectorSize::Bi), 16),
        ("vec3h", naga::Scalar::F16, Some(naga::VectorSize::Tri), 32),
        ("vec4h", naga::Scalar::F16, Some(naga::VectorSize::Quad), 32),
        ("vec3f", naga::Scalar::F32, Some(naga::VectorSize::Tri), 32),
    ] {
        let index = if size.is_some() { ".x" } else { "" };
        let lane = if scalar == naga::Scalar::F32 {
            "f32(input[0])"
        } else {
            "input[0]"
        };
        let source = format!(
            "enable f16;
@group(0) @binding(0) var<storage,read> input:array<f16>;
@group(0) @binding(1) var<storage,read_write> output:array<i32>;
@compute @workgroup_size(1) fn main() {{
  let result = frexp({constructor}({lane}));
  output[0] = result.exp{index};
  output[1] = i32(ldexp(result.fract,result.exp){index});
}}"
        );
        let p = compile_shader_module(&source, "分解/原生.wgsl", &options()).unwrap();
        let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
        let module = stage.naga29_module();
        let handle = module.special_types.predeclared_types
            [&naga::PredeclaredType::FrexpResult { size, scalar }];
        let naga::TypeInner::Struct {
            ref members,
            span: actual,
        } = module.types[handle].inner
        else {
            panic!("原生匿名结构")
        };
        assert_eq!(actual, span);
        assert_eq!((members[0].offset, members[1].offset), (0, span / 2));
        assert_eq!(module.types[members[0].ty].inner.scalar(), Some(scalar));
        assert_eq!(
            module.types[members[1].ty].inner.scalar(),
            Some(naga::Scalar::I32)
        );
    }
}

#[test]
fn half_decompositions_generate_both_real_backend_formats_from_either_author_source() {
    let native =
        compile_shader_module(include_str!("../math.wgsl"), "分解/原生.wgsl", &options()).unwrap();
    for p in [native, compile(include_str!("../math.xsl"))] {
        let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
        let module = stage.naga29_module();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::SHADER_FLOAT16,
        )
        .validate(module)
        .unwrap();
        let mut hlsl = String::new();
        naga::back::hlsl::Writer::new(
            &mut hlsl,
            &Default::default(),
            &naga::back::hlsl::PipelineOptions {
                entry_point: Some((naga::ShaderStage::Compute, "main".into())),
            },
        )
        .write(module, &info, None)
        .unwrap();
        for builtin in ["modf", "frexp"] {
            for input in ["half", "half2", "float", "float2"] {
                let signature = format!("naga_{builtin}({input} arg)");
                assert_eq!(hlsl.matches(&signature).count(), 1, "{signature}\n{hlsl}");
            }
        }
        for piece in [
            "naga_ldexp(half value, int exponent)",
            "naga_ldexp(half2 value, int2 exponent)",
            "ldexp(float(value), min(exponent, 15))",
            "frexp(float2(arg), other)",
        ] {
            assert!(hlsl.contains(piece), "{piece}\n{hlsl}");
        }
        let spirv = naga::back::spv::write_vec(
            module,
            &info,
            &Default::default(),
            Some(&naga::back::spv::PipelineOptions {
                shader_stage: naga::ShaderStage::Compute,
                entry_point: "main".into(),
            }),
        )
        .unwrap();
        // OpExtInst 12 与 GLSL.std.450 的三个指令号；资源和成员在真实产品逐字节验收。
        let mut instructions = &spirv[5..];
        let mut decompositions = [0; 3];
        while let Some(&instruction) = instructions.first() {
            let count = (instruction >> 16) as usize;
            assert!(count > 0 && count <= instructions.len());
            if instruction & 0xffff == 12 {
                match instructions[4] {
                    36 => decompositions[0] += 1, // ModfStruct
                    52 => decompositions[1] += 1, // FrexpStruct
                    53 => decompositions[2] += 1, // Ldexp
                    _ => {}
                }
            }
            instructions = &instructions[count..];
        }
        assert_eq!(decompositions, [4, 4, 3]);
    }
}

#[test]
fn half_ldexp_const_and_override_use_shared_exact_scaling_and_exponent_limits() {
    let native = r#"enable f16;
const scaled = ldexp(vec4h(0.5h,0x1p-14h,0x1.004p-14h,0x1.00cp-14h), vec4i(16,-1,-1,-1));
const tiny = ldexp(-1.0h,-2147483647i-1i);
const negative_zero = ldexp(-0.0h,16i);
const last_finite = ldexp(0x1.ffcp-1h,16i);
@group(0) @binding(0) var<storage,read_write> output:array<f32>;
@compute @workgroup_size(1) fn main() {
  output[0]=f32(scaled.x);
  output[1]=f32(scaled.y);
  output[2]=f32(scaled.z);
  output[3]=f32(scaled.w);
  output[4]=f32(tiny);
  output[5]=f32(negative_zero);
  output[6]=f32(last_finite);
}"#;
    let program = compile_shader_module(native, "半精度/原生.wgsl", &options()).unwrap();
    let words = crate::python::lowering::tests::numeric::words(&program);
    let midpoint_above = 2f32.powi(-15) + 2f32.powi(-23);
    assert_eq!(
        words,
        [
            32768f32,
            2f32.powi(-15),
            2f32.powi(-15),
            midpoint_above,
            -0.0,
            -0.0,
            65504.0
        ]
        .map(f32::to_bits)
    );
    let program = compile(
        r#"enable("f16")
exp:i32=override(i32(16),id=7)
value:f16=override(ldexp(f16(0.5),exp))
output:array[f16]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=value
"#,
    );
    specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let bad = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::I32(17),
    };
    let error = specialize_shader_stage(&program, "main", &[bad], Default::default()).unwrap_err();
    assert!(error.message.contains("ldexp exponent"), "{error}");
    let too_large = native.replace("vec4i(16,-1,-1,-1)", "vec4i(16,-1,17,-1)");
    let error = compile_shader_module(&too_large, "半精度/指数越界.wgsl", &options()).unwrap_err();
    assert!(error.message.contains("ldexp exponent"), "{error}");
    let overflow = native.replace("ldexp(0x1.ffcp-1h,16i)", "ldexp(1.0h,16i)");
    assert!(compile_shader_module(&overflow, "半精度/结果上溢.wgsl", &options()).is_err());
}
