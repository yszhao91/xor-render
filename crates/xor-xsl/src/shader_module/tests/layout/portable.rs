use super::*;

#[test]
fn equal_ir_offsets_span_and_stride_still_cannot_hide_lost_logical_alignment() {
    let program = compile(
        "struct S{@align(16)a:f32,b:f32,c:vec2f}@group(0)@binding(0)var<storage,read_write> value:S;@compute @workgroup_size(1)fn main(){value.a=1.;}",
    );
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let error = stage.into_wgsl().unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Unsupported);
    assert!(error.message.contains("规范"));
}

#[test]
fn ordinary_boolean_arrays_can_roundtrip_through_same_source_metadata_and_ir_normalization() {
    let source = "var<workgroup> values:array<vec3<bool>,3>;@compute @workgroup_size(1)fn main(){values[0]=vec3<bool>(true);}";
    let program = compile(source);
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let digest = stage.digest();
    let exported = stage.into_wgsl().unwrap();
    assert_eq!(exported.digest(), digest);
    assert_eq!(
        exported.reflection().entries[0].workgroup_storage_bytes,
        Some(48)
    );
}
