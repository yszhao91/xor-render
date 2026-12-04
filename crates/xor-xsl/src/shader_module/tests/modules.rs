use super::*;

#[test]
fn full_compute_keeps_original_source_without_surface_injection_or_pruning() {
    let program = compile(fixtures::COMPUTE);
    assert_eq!(program.source(), fixtures::COMPUTE);
    assert!(!program.source().contains("XorSurface"));
    assert_eq!(program.reflection().entries.len(), 1);
    let entry = &program.reflection().entries[0];
    assert_eq!(entry.name, "main");
    assert_eq!(entry.stage, ShaderModuleStage::Compute);
    assert_eq!(entry.workgroup_size, [8, 1, 1]);
    assert_eq!(entry.workgroup_size_overridable, [false; 3]);
    assert!(!entry.workgroup_storage_overridable);
    assert_eq!(entry.resources.len(), 3);
    let value = &program.reflection().overrides[0];
    assert_eq!(value.name.as_deref(), Some("GAIN"));
    assert_eq!(value.id, Some(7));
    assert!(value.has_default);
    assert_eq!(
        value.scalar,
        ShaderScalarType {
            kind: ShaderScalarKind::Uint,
            width: 4
        }
    );
}

#[test]
fn vertex_fragment_and_valid_discard_are_module_semantics_not_surface_policy() {
    let source = r#"
@vertex fn vs(@builtin(vertex_index) id:u32)->@builtin(position) vec4<f32> {
    return vec4<f32>(f32(id),0.0,0.0,1.0);
}
@fragment fn fs()->@location(0) vec4<f32> {
    discard;
    return vec4<f32>(0.0);
}
"#;
    let program = compile(source);
    assert_eq!(program.source(), source);
    assert_eq!(
        program.reflection().entries[0].stage,
        ShaderModuleStage::Vertex
    );
    assert_eq!(
        program.reflection().entries[1].stage,
        ShaderModuleStage::Fragment
    );
}

#[test]
fn library_without_explicit_exports_remains_an_honest_unsupported_contract() {
    let error = compile_shader_module(
        "fn helper()->u32{return 1u;}",
        "library.wgsl",
        &Default::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Stage);
    assert!(error.message.contains("Library"));
}

#[test]
fn override_without_default_and_override_workgroup_dimensions_are_preserved() {
    let source = r#"
@id(4) override WIDTH:u32;
var<workgroup> tile:array<u32,WIDTH>;
@compute @workgroup_size(WIDTH) fn kernel() { tile[0]=1u; }
"#;
    let program = compile(source);
    assert!(!program.reflection().overrides[0].has_default);
    assert_eq!(
        program.reflection().entries[0].workgroup_size_overridable,
        [true, false, false]
    );
    assert!(program.reflection().entries[0].workgroup_storage_overridable);
    assert_eq!(program.source(), source);
}

#[test]
fn divergent_workgroup_barrier_is_rejected_by_shared_validation() {
    for source in [
        "@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32) { if lane==0u { workgroupBarrier(); } }",
        "@compute @workgroup_size(8) fn main(@builtin(global_invocation_id) id:vec3<u32>) { if id.x==0u { workgroupBarrier(); } }",
        "@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32) { if lane==0u { return; } workgroupBarrier(); }",
        "fn wait() {workgroupBarrier();} @compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32) { loop { if lane==0u {break;} wait(); break; } }",
    ] {
        let error = compile_shader_module(source, "barrier.wgsl", &Default::default()).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
    }
    compile(
        "@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32) { if lane==0u { let value=lane+1u; } }",
    );
}

#[test]
fn actual_stage_builtin_rules_are_not_disabled_to_admit_modules() {
    let source = "@compute @workgroup_size(1) fn main(@builtin(position) position:vec4<f32>) {}";
    let error = compile_shader_module(source, "wrong-stage.wgsl", &Default::default()).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
}
