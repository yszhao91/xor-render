//! 常量错误发生于作者创建，override错误发生于特化，let和普通参数保运行期资格。
use super::*;
fn option(value: f32) -> ShaderModuleOverrideValue {
    ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::F32(value),
    }
}
#[test]
fn binary16_out_of_finite_range_rejects_const_and_override_but_keeps_dynamic_let_legal() {
    for call in [
        "quantizeToF16(V)",
        "unpack2x16float(pack2x16float(vec2f(V,1.0))).x",
    ] {
        let body = format!(
            "@group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){{output[0]={call};}}"
        );
        for invalid in [65505.0, -65505.0, 1.0e10] {
            let source = format!("const V:f32={invalid}; {body}");
            assert!(compile_shader_module(&source, "非法常量.wgsl", &Default::default()).is_err());
        }
        let program = native(&format!("@id(7) override V:f32=1.0; {body}"));
        for invalid in [65505.0, -65505.0, 1.0e10] {
            assert!(
                specialize_shader_stage(&program, "main", &[option(invalid)], Default::default())
                    .is_err()
            );
        }
        for valid in [65504.0, -65504.0, -0.0] {
            specialize_shader_stage(&program, "main", &[option(valid)], Default::default())
                .unwrap();
        }
        let runtime_body = body.replace(call, &call.replace('V', "runtime_value"));
        let runtime_body = runtime_body.replace("fn main(){", "fn main(){let runtime_value=V;");
        let program = native(&format!("@id(7) override V:f32=1.0; {runtime_body}"));
        specialize_shader_stage(&program, "main", &[option(1.0e10)], Default::default()).unwrap();
        let body = body.replace(call, "apply(V)");
        let helper = format!("fn apply(V:f32)->f32{{return {call};}}");
        let program = native(&format!("@id(7) override V:f32=1.0; {helper} {body}"));
        specialize_shader_stage(&program, "main", &[option(1.0e10)], Default::default()).unwrap();
    }
}

#[test]
fn floating_override_domain_is_checked_after_actual_specialization_not_as_runtime() {
    for (name, invalid, valid) in [
        ("acosh", 0.5, 1.0),
        ("atanh", 1.0, 0.5),
        ("cosh", 1000.0, 0.5),
    ] {
        let program = native(&format!(
            "@id(7) override V:f32={valid}; @group(0) @binding(0) var<storage,read_write> output:array<f32>; @compute @workgroup_size(1) fn main(){{output[0]={name}(V);}}"
        ));
        assert!(
            specialize_shader_stage(&program, "main", &[option(invalid)], Default::default())
                .is_err()
        );
        specialize_shader_stage(&program, "main", &[option(valid)], Default::default()).unwrap();
    }
}
#[test]
fn hyperbolic_domain_errors_are_not_evaded_by_runtime_only_lowering() {
    for expression in ["acosh(0.5)", "atanh(1.0)", "atanh(-1.0)", "cosh(1000.0)"] {
        let source = format!(
            "V:f32=override({expression})\noutput:array[f32]=storage(group=0,binding=0,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=V\n"
        );
        assert!(
            compile_python_module(&source, "双曲常量.xsl", &Default::default()).is_err(),
            "{expression}"
        );
    }
}
