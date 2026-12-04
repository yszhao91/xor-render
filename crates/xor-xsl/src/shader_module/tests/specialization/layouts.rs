use super::*;

#[test]
fn real_override_workgroup_and_array_layout_are_fully_resolved() {
    let source = r#"
@id(9) override WIDTH:u32=4u;
var<workgroup> tile:array<vec3<f32>,WIDTH*2u>;
@group(0) @binding(0) var<storage,read_write> values:array<f32>;
@compute @workgroup_size(WIDTH,2,1)
fn main(@builtin(local_invocation_index) lane:u32){tile[lane]=vec3<f32>(1.0); workgroupBarrier(); values[lane]=tile[lane].x;}
"#;
    let program = compile(source);
    assert!(program.reflection().entries[0].workgroup_size_overridable[0]);
    assert!(program.reflection().entries[0].workgroup_storage_overridable);
    let specialized = specialize(
        &program,
        "main",
        &[identified(9, ShaderModuleScalarValue::U32(8))],
    );
    let entry = &specialized.reflection().entries[0];
    assert_eq!(entry.workgroup_size, [8, 2, 1]);
    assert_eq!(entry.workgroup_size_overridable, [false; 3]);
    assert!(!entry.workgroup_storage_overridable);
    let (_, tile) = specialized
        ._module
        .global_variables
        .iter()
        .find(|(_, v)| v.space == naga::AddressSpace::WorkGroup)
        .unwrap();
    let naga::TypeInner::Array {
        size: naga::ArraySize::Constant(count),
        stride,
        ..
    } = specialized._module.types[tile.ty].inner
    else {
        panic!("特化后必须是实际固定数组")
    };
    assert_eq!(count.get(), 16);
    assert_eq!(stride, 16);
}

#[test]
fn specialization_rejects_zero_workgroup_and_both_author_and_generated_quota_overruns() {
    let source = "override WIDTH:u32=1u; @compute @workgroup_size(WIDTH) fn main(){}";
    let program = compile(source);
    assert!(
        specialize_shader_module(
            &program,
            "main",
            &[named("WIDTH", ShaderModuleScalarValue::U32(0))],
            Default::default()
        )
        .is_err()
    );
    for limits in [
        ShaderModuleLimits {
            max_source_bytes: source.len() - 1,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_ir_items: program.reflection().ir_items - 1,
            ..Default::default()
        },
        ShaderModuleLimits {
            max_entry_points: 0,
            ..Default::default()
        },
    ] {
        let error = specialize_shader_module(&program, "main", &[], limits).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Budget);
    }
    let small = compile("@compute @workgroup_size(1) fn main(){}");
    let emitted = specialize(&small, "main", &[]);
    assert!(emitted.source().len() > small.source().len());
    let limits = ShaderModuleLimits {
        max_source_bytes: small.source().len(),
        ..Default::default()
    };
    let error = specialize_shader_module(&small, "main", &[], limits).unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Budget);
    assert_eq!(error.filename, "<shader-module-specialized.wgsl>");
}
