//! 指数独立阶段资格：base运行期也不洗掉Const/Override指数，let/参数仍是Runtime。
use super::*;
const INPUT: &str = "@group(0) @binding(0) var<storage,read> source:array<f32>;";
fn float_module(prefix: &str, body: &str) -> String {
    format!(
        "{prefix} {INPUT} @group(0) @binding(1) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){{{body}}}"
    )
}
#[test]
fn ldexp_const_exponent_is_checked_even_with_dynamic_base_and_per_vector_lane() {
    for call in [
        "ldexp(source[0],129i)",
        "ldexp(vec2f(source[0]),vec2i(128,129))",
        "ldexp(0.0,129i)",
    ] {
        let error = compile_shader_module(
            &float_module("", &format!("let v={call};")),
            "独立指数.wgsl",
            &Default::default(),
        )
        .unwrap_err();
        assert!(error.message.contains("ldexp exponent"), "{error}");
    }
    native(&float_module("", "output[0]=ldexp(source[0],128i);"));
    assert!(
        compile_shader_module(
            &float_module("", "output[0]=ldexp(1.0,128i);"),
            "结果溢出.wgsl",
            &Default::default()
        )
        .is_err()
    );
}
#[test]
fn ldexp_override_exponent_checks_original_stage_while_runtime_let_and_parameters_stay_legal() {
    let p = native(&float_module(
        "@id(7) override E:i32=1;",
        "output[0]=ldexp(source[0],E);",
    ));
    for e in [129, i32::MAX] {
        let error = specialize_shader_stage(&p, "main", &[signed_override(e)], Default::default())
            .unwrap_err();
        assert!(error.message.contains("ldexp exponent"), "{error}");
    }
    specialize_shader_stage(&p, "main", &[signed_override(128)], Default::default()).unwrap();
    for (prefix, body) in [
        (
            "@id(7) override E:i32=1;",
            "let runtime_e=E;output[0]=ldexp(source[0],runtime_e);",
        ),
        (
            "@id(7) override E:i32=1;fn apply(x:f32,k:i32)->f32{return ldexp(x,k);}",
            "output[0]=apply(source[0],E);",
        ),
    ] {
        let p = native(&float_module(prefix, body));
        specialize_shader_stage(&p, "main", &[signed_override(129)], Default::default()).unwrap();
    }
    native(&float_module(
        "",
        "let runtime_e=129i;output[0]=ldexp(source[0],runtime_e);",
    ));
}
#[test]
fn python_const_and_override_ldexp_exponent_errors_are_not_downgraded_to_runtime() {
    let source = "E:i32=override(i32(1),id=7)\nsource:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=ldexp(source[0],E)\n";
    let p = python(source);
    assert!(
        specialize_shader_stage(&p, "main", &[signed_override(129)], Default::default()).is_err()
    );
    let runtime = source.replace(
        "    output[0]=ldexp(source[0],E)",
        "    runtime_e=E\n    output[0]=ldexp(source[0],runtime_e)",
    );
    let p = python(&runtime);
    specialize_shader_stage(&p, "main", &[signed_override(129)], Default::default()).unwrap();
    let direct = source.replace("ldexp(source[0],E)", "ldexp(source[0],i32(129))");
    assert!(compile_python_module(&direct, "常量指数.xsl", &Default::default()).is_err());
}
#[test]
fn bitcast_nonfinite_const_override_reject_but_dynamic_runtime_keeps_original_capability() {
    for bits in [0x7f800000u32, 0xff800000, 0x7fc00001] {
        let s = float_module("", &format!("output[0]=bitcast<f32>({bits}u);"));
        assert!(compile_shader_module(&s, "非法常量bits.wgsl", &Default::default()).is_err());
    }
    let src = "@id(7) override W:u32=0x3f800000u; @group(0) @binding(1) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){output[0]=bitcast<f32>(W);}";
    let p = native(src);
    let option = ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::U32(0x7fc00001),
    };
    assert!(
        specialize_shader_stage(
            &p,
            "main",
            std::slice::from_ref(&option),
            Default::default()
        )
        .is_err()
    );
    let runtime = src.replace(
        "output[0]=bitcast<f32>(W);",
        "let runtime_word=W;output[0]=bitcast<f32>(runtime_word);",
    );
    specialize_shader_stage(&native(&runtime), "main", &[option], Default::default()).unwrap();
    python(
        "source:array[u32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=bitcast[f32](source[0])\n",
    );
}
