//! 原 WGSL 位重组、同核阶段和实际两种 GPU writer 输出。
use super::*;
use crate::python::lowering::tests::numeric::words;

#[test]
fn half_bitcast_constants_preserve_binary16_order_and_signed_zero() {
    let native = r#"enable f16;
const source_lanes=bitcast<vec4h>(vec2u(0x80000001u,0x04007bffu));
const same=bitcast<vec4h>(source_lanes);
@group(0) @binding(0) var<storage,read_write> output:array<u32>;
@compute @workgroup_size(1) fn main() {
    output[0]=bitcast<vec2u>(same).x;
    output[1]=bitcast<u32>(bitcast<vec2i>(same).y);
    output[2]=bitcast<u32>(bitcast<f32>(same.zw));
    output[3]=bitcast<u32>(f32(bitcast<f16>(same.y)));
}"#;
    let python = r#"enable("f16")
source_lanes=bitcast[vec4h](uvec2(u32(0x80000001),u32(0x04007bff)))
same=bitcast[vec4h](source_lanes)
output:array[u32]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=bitcast[uvec2](same).x
    output[1]=bitcast[u32](bitcast[ivec2](same).y)
    output[2]=bitcast[u32](bitcast[f32](same.zw))
    output[3]=bitcast[u32](f32(bitcast[f16](same.y)))
"#;
    let native = compile_shader_module(native, "位拼接/原生.wgsl", &options()).unwrap();
    let expected = [0x8000_0001, 0x0400_7bff, 0x0400_7bff, 0x8000_0000];
    assert_eq!(words(&native), expected);
    assert_eq!(words(&compile(python)), expected);
}

#[test]
fn half_bitcast_invalid_shape_nonfinite_const_and_capability_remain_guarded() {
    for expression in [
        "bitcast<f16>(1u)",
        "bitcast<vec4h>(vec3u(1u))",
        "bitcast<vec2i>(vec2h(1.0h))",
        "bitcast<vec2h>(0x7c003c00u)",
    ] {
        let source =
            format!("enable f16; const C={expression}; @compute @workgroup_size(1) fn main(){{}}");
        assert!(
            compile_shader_module(&source, "位拼接/非法.wgsl", &options()).is_err(),
            "{source}"
        );
    }
}

#[test]
fn half_bitcast_preserves_infinity_and_quiet_nan_creation_errors() {
    let native =
        compile_shader_module(include_str!("bitcast.wgsl"), "位拼接/原生.wgsl", &options())
            .unwrap();
    let python = compile(include_str!("bitcast.xsl"));

    for (word, expected) in [
        (0x7c00_3c00, "Float literal is infinite"),
        (0x7e00_3c00, "Float literal is NaN"),
    ] {
        let wgsl_const = format!(
            "enable f16; const C=bitcast<vec2h>(0x{word:08x}u); @compute @workgroup_size(1) fn main(){{}}"
        );
        let Err(native_error) = compile_shader_module(&wgsl_const, "半精度常量.wgsl", &options())
        else {
            panic!("WGSL创建期应拒绝0x{word:08x}");
        };
        assert!(
            native_error.to_string().contains(expected),
            "{native_error}"
        );

        let python_const = format!(
            "enable(\"f16\")\nC=bitcast[vec2h](u32(0x{word:08x}))\noutput:array[u32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=bitcast[u32](C)\n"
        );
        let python_error = reject(&python_const);
        assert!(
            python_error.to_string().contains(expected),
            "{python_error}"
        );

        let supplied = ShaderModuleOverrideValue {
            selector: ShaderModuleOverrideSelector::Id(7),
            value: ShaderModuleScalarValue::U32(word),
        };
        for author in [&native, &python] {
            let Err(error) = specialize_shader_stage(
                author,
                "main",
                std::slice::from_ref(&supplied),
                Default::default(),
            ) else {
                panic!("0x{word:08x}的原typed override应在特化拒绝");
            };
            assert!(error.to_string().contains(expected), "{error}");
        }
    }
}

#[test]
fn half_runtime_bitcast_uses_native_instructions_and_keeps_portable_shape() {
    let source = include_str!("bitcast.wgsl");
    let p = compile_shader_module(source, "位拼接/原生.wgsl", &options()).unwrap();
    let python = compile(include_str!("bitcast.xsl"));
    specialize_shader_stage(&python, "main", &[], Default::default()).unwrap();
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let module = stage.naga29_module();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::SHADER_FLOAT16,
    )
    .validate(module)
    .unwrap();
    assert!(
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::SHADER_FLOAT16_IN_FLOAT32,
        )
        .validate(module)
        .is_err()
    );
    let pipeline = naga::back::hlsl::PipelineOptions {
        entry_point: Some((naga::ShaderStage::Compute, "main".into())),
    };
    let options = naga::back::hlsl::Options {
        shader_model: naga::back::hlsl::ShaderModel::V6_2,
        ..Default::default()
    };
    let mut hlsl = String::new();
    naga::back::hlsl::Writer::new(&mut hlsl, &options, &pipeline)
        .write(module, &info, None)
        .unwrap();
    for token in [
        "asfloat16(uint16_t(",
        "uint(asuint16(",
        "naga_bitcast_to_f16(uint2 arg)",
        "naga_bitcast_from_f16(half4 arg)",
    ] {
        assert!(hlsl.contains(token), "{token}\n{hlsl}");
    }
    assert!(
        !hlsl.contains("f32tof16(") && !hlsl.contains("f16tof32("),
        "{hlsl}"
    );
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
    let mut instructions = &spirv[5..];
    let mut bitcasts = 0;
    while let Some(&inst) = instructions.first() {
        let count = (inst >> 16) as usize;
        assert!(count > 0 && count <= instructions.len());
        if inst & 0xffff == 124 {
            bitcasts += 1;
        }
        if inst & 0xffff == 12 {
            assert!(!matches!(instructions[4], 58 | 62));
        }
        instructions = &instructions[count..];
    }
    assert!(bitcasts >= 8);
    assert!(stage.into_wgsl().is_ok());
}
