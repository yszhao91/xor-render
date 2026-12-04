//! 同一Validator检查所有真实F16 Literal，不能只在Python包装或误拒运行时窄化。
use super::*;
fn options() -> ShaderModuleOptions {
    ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16.bits(),
        )
        .unwrap(),
        ..Default::default()
    }
}
fn native(source: &str) -> std::sync::Arc<CompiledShaderModule> {
    compile_shader_module(source, "半精度/原生阶段.wgsl", &options())
        .unwrap_or_else(|e| panic!("{e}\n{source}"))
}
#[test]
fn native_function_body_literal_half_overflow_is_a_creation_error_not_runtime_indeterminate() {
    for expression in [
        "f16(70000.0f)",
        "f16(-70000.0f)",
        "f16(65505.0f)",
        "f16(65519.0f)",
        "f16(65520.0f)",
        "f16(-65505.0f)",
        "f16(-65519.0f)",
        "f16(-65520.0f)",
        "f16(65505i)",
        "f16(65519u)",
        "f16(-65505i)",
        "f16(0.0f)/f16(0.0f)",
    ] {
        let source = format!(
            "enable f16; @group(0) @binding(0) var<storage,read_write> output:array<f16>; @compute @workgroup_size(1) fn main(){{output[0]={expression};}}"
        );
        assert!(
            compile_shader_module(&source, "原生函数体常量.wgsl", &options()).is_err(),
            "{source}"
        );
    }
}
#[test]
fn native_module_const_half_limits_reject_nonfinite_and_preserve_finite_maximum() {
    let source = |value: &str| {
        format!(
            "enable f16; const value=f16({value}); @group(0) @binding(0) var<storage,read_write> output:array<f16>; @compute @workgroup_size(1) fn main(){{output[0]=value;}}"
        )
    };
    assert!(compile_shader_module(&source("70000.0f"), "越界模块常量.wgsl", &options()).is_err());
    native(&source("65504.0f"));
    native(&source("-65504.0f"));
}
#[test]
fn native_f16_hexadecimal_literals_require_exact_representability() {
    let source = |literal: &str| {
        format!(
            "enable f16; const value={literal}; @group(0) @binding(0) var<storage,read_write> output:array<f16>; @compute @workgroup_size(1) fn main(){{output[0]=value;}}"
        )
    };
    for literal in [
        "0x3.2p+2h",
        "0x1p-14h",
        "0x1p-24h",
        "0x1.ffcp15h",
        "-0x0p0h",
    ] {
        let p = native(&source(literal));
        specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    }
    for literal in ["0x1.002p0h", "0x1.000001p0h", "0x1p-25h", "0x1p16h"] {
        let error =
            compile_shader_module(&source(literal), "不可精确表示.wgsl", &options()).unwrap_err();
        assert!(
            error.message.contains("numeric literal not representable"),
            "{error}"
        );
    }
}

#[test]
fn override_dependent_half_overflow_waits_for_pipeline_specialization() {
    let p = native(
        "enable f16; @id(7) override magnitude:f32=1.0f; @group(0) @binding(0) var<storage,read_write> output:array<f16>; @compute @workgroup_size(1) fn main(){output[0]=f16(magnitude);}",
    );
    specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
    let value = |number| ShaderModuleOverrideValue {
        selector: ShaderModuleOverrideSelector::Id(7),
        value: ShaderModuleScalarValue::F32(number),
    };
    specialize_shader_stage(&p, "main", &[value(65504.0)], Default::default()).unwrap();
    for x in [
        65505.0, 65519.0, 65520.0, 70000.0, -65505.0, -65519.0, -65520.0, -70000.0,
    ] {
        assert!(
            specialize_shader_stage(&p, "main", &[value(x)], Default::default()).is_err(),
            "{x}"
        );
    }
}
#[test]
fn actual_storage_float_to_half_conversion_is_still_a_legal_runtime_expression_in_both_languages() {
    let native = native(
        "enable f16; @group(0) @binding(0) var<storage,read> input_values:array<f32>; @group(0) @binding(1) var<storage,read_write> output_values:array<f16>; @compute @workgroup_size(1) fn main(){output_values[0]=f16(input_values[0]);}",
    );
    let python=crate::frontend::compile_python_module("enable(\"f16\")\ninput_values:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput_values:array[f16]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output_values[0]=f16(input_values[0])\n", "运行时窄化.xsl", &options()).unwrap();
    for p in [native, python] {
        let stage = specialize_shader_stage(&p, "main", &[], Default::default()).unwrap();
        let ir = stage.naga29_module();
        assert!(
            ir.entry_points[0]
                .function
                .expressions
                .iter()
                .any(|(_, e)| matches!(
                    e,
                    naga::Expression::As {
                        kind: naga::ScalarKind::Float,
                        convert: Some(2),
                        ..
                    }
                ))
        );
    }
}
