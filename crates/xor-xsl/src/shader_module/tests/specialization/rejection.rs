use super::*;

#[test]
fn unknown_duplicate_alias_wrong_type_and_nonfinite_overrides_are_rejected() {
    let program = compile(SCALARS);
    let cases = vec![
        vec![named("missing", ShaderModuleScalarValue::F32(1.0))],
        vec![identified(99, ShaderModuleScalarValue::U32(1))],
        vec![
            named("gain", ShaderModuleScalarValue::F32(1.0)),
            identified(7, ShaderModuleScalarValue::F32(2.0)),
        ],
        vec![
            named("count", ShaderModuleScalarValue::U32(1)),
            named("count", ShaderModuleScalarValue::U32(1)),
        ],
        vec![named("gain", ShaderModuleScalarValue::U32(1))],
        vec![named("enabled", ShaderModuleScalarValue::I32(1))],
        vec![named("signed_value", ShaderModuleScalarValue::F32(1.0))],
        vec![named("gain", ShaderModuleScalarValue::F32(f32::NAN))],
        vec![named("gain", ShaderModuleScalarValue::F32(f32::INFINITY))],
        vec![named(
            "gain",
            ShaderModuleScalarValue::F32(f32::NEG_INFINITY),
        )],
    ];
    for values in cases {
        let error =
            specialize_shader_module(&program, "kernel7", &values, Default::default()).unwrap_err();
        assert_eq!(
            error.kind,
            ShaderModuleDiagnosticKind::Validation,
            "{error}"
        );
        assert_eq!(error.filename, "<shader-module-input.wgsl>");
    }
    let error = specialize_shader_module(&program, "unknown", &[], Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Stage);
}

#[test]
fn specializer_keeps_true_target_instead_of_naga_internal_all_capabilities() {
    let source = "enable f16; override amount:f32=1.0; var<workgroup> half_values:array<f16,8>; @group(0) @binding(0) var<storage,read_write> values:array<f32>; @compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32){half_values[lane]=f16(values[lane])*f16(amount); workgroupBarrier(); values[lane]=f32(half_values[7u-lane]);}";
    let target =
        ShaderModuleTarget::from_naga29_bits(naga::valid::Capabilities::SHADER_FLOAT16.bits())
            .unwrap();
    let program = compile_shader_module(
        source,
        "half.wgsl",
        &ShaderModuleOptions {
            target,
            ..Default::default()
        },
    )
    .unwrap();
    let specialized = specialize(
        &program,
        "main",
        &[named("amount", ShaderModuleScalarValue::F32(2.0))],
    );
    assert_eq!(specialized.target(), target);
    assert!(
        compile_shader_module(specialized.source(), "baseline.wgsl", &Default::default()).is_err()
    );
}
