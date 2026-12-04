//! 两种作者语言的匿名分解共用创建期常量与 override 特化。
use super::*;
use crate::python::lowering::tests::numeric::{specialized_words, words};

#[test]
fn constant_decomposition_preserves_vector_fields_signed_zero_and_finite_limits() {
    let native = r#"enable f16;
const halves=modf(vec3h(-2.75h,-0.0h,5.960464477539063e-8h));
const scales=frexp(vec4f(-1.625f,32768.0f,-0.0f,bitcast<f32>(0x7f7fffffu)));
const whole=modf(-2.0f);
const tiny=frexp(0.00006103515625h);
const_assert halves.whole.x == -2.0h;
const_assert tiny.exp == -13i;
@group(0) @binding(0) var<storage,read_write> output:array<f32>;
@compute @workgroup_size(1) fn main() {
    output[0]=f32(halves.fract.x);
    output[1]=f32(halves.fract.y);
    output[2]=f32(halves.whole.y);
    output[3]=f32(halves.fract.z);
    output[4]=scales.fract.x;
    output[5]=f32(scales.exp.y);
    output[6]=scales.fract.z;
    output[7]=scales.fract.w;
    output[8]=f32(scales.exp.w);
    output[9]=whole.fract;
    output[10]=f32(tiny.fract);
}"#;
    let python = r#"enable("f16")
halves=modf(vec3h(f16(-2.75),f16(-0.0),f16(5.960464477539063e-8)))
scales=frexp(vec4(-1.625,32768.0,-0.0,bitcast[f32](u32(0x7f7fffff))))
whole=modf(-2.0)
tiny=frexp(f16(0.00006103515625))
assert halves.whole.x == f16(-2.0)
assert tiny.exp == i32(-13)
output:array[f32]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=f32(halves.fract.x)
    output[1]=f32(halves.fract.y)
    output[2]=f32(halves.whole.y)
    output[3]=f32(halves.fract.z)
    output[4]=scales.fract.x
    output[5]=f32(scales.exp.y)
    output[6]=scales.fract.z
    output[7]=scales.fract.w
    output[8]=f32(scales.exp.w)
    output[9]=whole.fract
    output[10]=f32(tiny.fract)
"#;
    let expected = [
        (-0.75f32).to_bits(),
        0x8000_0000,
        0x8000_0000,
        0x3380_0000,
        (-0.8125f32).to_bits(),
        16f32.to_bits(),
        0x8000_0000,
        0x3f7f_ffff,
        128f32.to_bits(),
        0x8000_0000,
        0.5f32.to_bits(),
    ];
    let source = compile_shader_module(native, "创建期分解.wgsl", &options()).unwrap();
    assert_eq!(words(&source), expected);
    assert_eq!(words(&compile(python)), expected);
}

#[test]
fn constant_decomposition_builds_the_real_unnamed_vec3_layout() {
    let input = r#"enable f16;
const h=modf(vec3h(0.75h,-1.5h,2.5h));
const w=modf(vec3f(0.75f,-1.5f,2.5f));
@group(0) @binding(0) var<storage,read_write> output:array<f32>;
@compute @workgroup_size(1) fn main() {
    var hc = h;
    var wc = w;
    output[0]=f32(hc.whole.z)+wc.whole.z;
}"#;
    let p = compile_shader_module(input, "匿名分解布局.wgsl", &options()).unwrap();
    let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let ir = stage.naga29_module();
    for (scalar, expected) in [(naga::Scalar::F16, 8), (naga::Scalar::F32, 16)] {
        let key = naga::PredeclaredType::ModfResult {
            size: Some(naga::VectorSize::Tri),
            scalar,
        };
        let handle = ir.special_types.predeclared_types[&key];
        let naga::TypeInner::Struct { ref members, span } = ir.types[handle].inner else {
            panic!("预声明匿名结构");
        };
        assert_eq!(span, expected * 2);
        assert_eq!((members[0].offset, members[1].offset), (0, expected));
        assert!(
            ir.entry_points[0]
                .function
                .local_variables
                .iter()
                .any(|(_, var)| var.ty == handle)
        );
    }
}

#[test]
fn constant_decomposition_respects_override_stage_in_both_languages() {
    let native = r#"enable f16;
@id(7) override source:f32=2.75f;
override whole:f16=modf(f16(source)).whole;
override fraction:f16=frexp(f16(source)).fract;
override power:i32=frexp(f16(source)).exp;
@group(0) @binding(0) var<storage,read_write> output:array<f32>;
@compute @workgroup_size(1) fn main() {
    output[0]=f32(whole);
    output[1]=f32(fraction);
    output[2]=f32(power);
}"#;
    let python = r#"enable("f16")
source:f32=override(2.75,id=7)
whole:f16=override(modf(f16(source)).whole)
fraction:f16=override(frexp(f16(source)).fract)
power:i32=override(frexp(f16(source)).exp)
output:array[f32]=storage(group=0,binding=0,access="read_write")
@compute(workgroup_size=(1,1,1))
def main()->None:
    output[0]=f32(whole)
    output[1]=f32(fraction)
    output[2]=f32(power)
"#;
    let native_module = compile_shader_module(native, "分解特化.wgsl", &options()).unwrap();
    let inputs = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::F32(-1.625),
    };
    for p in [native_module, compile(python)] {
        assert_eq!(words(&p), [2.0f32, 0.6875, 2.0].map(f32::to_bits));
        let stage = specialize_shader_stage(
            &p,
            "main",
            std::slice::from_ref(&inputs),
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            specialized_words(&stage),
            [-1.0f32, -0.8125, 1.0].map(f32::to_bits)
        );
    }
    let illegal = native.replace("override whole:f16", "const whole:f16");
    assert!(compile_shader_module(&illegal, "分解阶段错误.wgsl", &options()).is_err());
}
