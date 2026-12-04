use super::*;

#[test]
fn unknown_naga_bits_are_rejected_and_known_bits_do_not_mean_device_admission() {
    assert!(ShaderModuleTarget::from_naga29_bits(1u64 << 63).is_err());
    let source = "enable f16; const value:f16=1.0h; @compute @workgroup_size(1) fn main() { let other=value+1.0h; }";
    assert!(compile_shader_module(source, "half.wgsl", &Default::default()).is_err());
    let options = ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(
            naga::valid::Capabilities::SHADER_FLOAT16.bits(),
        )
        .unwrap(),
        ..Default::default()
    };
    let program = compile_shader_module(source, "half.wgsl", &options).unwrap();
    assert_eq!(program.target(), options.target);
    assert_eq!(NAGA_VERSION, "29.0.1");
}

#[test]
fn legal_source_identity_is_independent_of_compile_quota_but_includes_target() {
    let source = fixtures::COMPUTE;
    let baseline = compile(source);
    let mut options = ShaderModuleOptions::default();
    options.limits.max_source_bytes = source.len();
    options.limits.max_ir_items = baseline.reflection().ir_items;
    options.limits.max_resources = 3;
    options.limits.max_entry_points = 1;
    assert_eq!(
        baseline.digest(),
        compile_shader_module(source, "another.wgsl", &options)
            .unwrap()
            .digest()
    );
    options.target =
        ShaderModuleTarget::from_naga29_bits(naga::valid::Capabilities::SHADER_FLOAT16.bits())
            .unwrap();
    assert_ne!(
        baseline.digest(),
        compile_shader_module(source, "module.wgsl", &options)
            .unwrap()
            .digest()
    );
}

#[test]
fn actual_entry_bodies_resources_and_source_are_bounded_before_publication() {
    let program = compile(fixtures::COMPUTE);
    for limits in [
        ShaderModuleLimits {
            max_source_bytes: fixtures::COMPUTE.len() - 1,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_ir_items: program.reflection().ir_items - 1,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_resources: 2,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_entry_points: 0,
            ..Default::default()
        },
    ] {
        let options = ShaderModuleOptions {
            limits,
            ..Default::default()
        };
        let error = compile_shader_module(fixtures::COMPUTE, "limit.wgsl", &options).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Budget);
    }
    assert!(program.reflection().ir_items > program._module.types.len());
    let expected = program
        ._module
        .entry_points
        .iter()
        .map(|e| e.function.expressions.len())
        .sum::<usize>();
    assert!(program.reflection().ir_items > expected);
}
