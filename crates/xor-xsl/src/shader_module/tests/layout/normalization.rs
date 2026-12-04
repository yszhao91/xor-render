use super::*;

fn named<'a>(module: &'a naga::Module, name: &str) -> &'a naga::Type {
    module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some(name))
        .unwrap()
        .1
}

#[test]
fn nested_nonbool_alignment_repairs_real_member_offset_and_buffer_minimum() {
    let source = "struct Cell{@align(32)x:f32,y:f32}struct Payload{header:u32,cells:array<Cell>}\n\
        @group(0)@binding(0)var<storage,read> data:Payload;@group(0)@binding(1)var<storage,read_write> output:array<u32>;\n\
        @compute @workgroup_size(1)fn main(){output[0]=bitcast<u32>(data.cells[0].y);}";
    let program = compile(source);
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let naga::TypeInner::Struct { members, span } = &named(stage.naga29_module(), "Payload").inner
    else {
        panic!()
    };
    assert_eq!((members[1].offset, *span), (32, 64));
    let ShaderModuleResourceKind::Buffer { layout, .. } = stage.reflection().resources[0].kind
    else {
        panic!()
    };
    assert_eq!(layout.minimum_size, Some(64));
}

#[test]
fn bool_width_is_unchanged_while_real_struct_and_array_layout_are_normalized() {
    let program = compile(
        "struct S{a:bool,@size(15)b:bool}var<workgroup> value:array<S,5>;@compute @workgroup_size(1)fn main(){value[0].b=true;}",
    );
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let naga::TypeInner::Struct { members, span } = &named(stage.naga29_module(), "S").inner else {
        panic!()
    };
    assert_eq!((members[1].offset, *span), (4, 20));
    assert!(stage.naga29_module().types.iter().any(|(_, ty)| matches!(
        ty.inner,
        naga::TypeInner::Scalar(naga::Scalar {
            kind: naga::ScalarKind::Bool,
            width: 1
        })
    )));
    assert_eq!(
        stage.reflection().entries[0].workgroup_storage_bytes,
        Some(112)
    );
    assert_eq!(program.layout_work(), stage.layout_work());
}

#[test]
fn override_actual_count_and_each_entry_use_the_same_layout_owner() {
    let program = compile(
        "override WIDTH:u32=5u;var<workgroup> value:array<bool,WIDTH>;var<workgroup> other:bool;\n\
        fn helper(){value[0]=true;}@compute @workgroup_size(1)fn main(){helper();}@compute @workgroup_size(1)fn small(){other=true;}",
    );
    assert_eq!(
        program.reflection().entries[0].workgroup_storage_bytes,
        None
    );
    assert_eq!(
        program.reflection().entries[1].workgroup_storage_bytes,
        Some(16)
    );
    let stage = specialize_shader_stage(
        &program,
        "main",
        &[ShaderModuleOverrideValue {
            selector: ShaderModuleOverrideSelector::Name("WIDTH".into()),
            value: ShaderModuleScalarValue::U32(17),
        }],
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        stage.reflection().entries[0].workgroup_storage_bytes,
        Some(80)
    );
    assert!(!stage.reflection().entries[0].workgroup_storage_overridable);
}

#[test]
fn uniform_alignment_is_normalized_before_original_naga_layout_validation() {
    let program = compile(
        "const A:u32=32u;struct Inner{@align(A)x:f32,y:f32}struct Params{header:f32,cell:Inner}\n\
        @group(0)@binding(0)var<uniform> data:Params;@group(0)@binding(1)var<storage,read_write> output:array<u32>;\n\
        @compute @workgroup_size(1)fn main(){output[0]=bitcast<u32>(data.cell.y);}",
    );
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let naga::TypeInner::Struct { members, span } = &named(stage.naga29_module(), "Params").inner
    else {
        panic!()
    };
    assert_eq!((members[1].offset, *span), (32, 64));
    let ShaderModuleResourceKind::Buffer { layout, .. } = &stage.reflection().resources[0].kind
    else {
        panic!()
    };
    assert_eq!(layout.minimum_size, Some(64));
    assert_eq!(program.layout_work().probes, 1);
}

#[test]
fn invalid_uniform_stride_and_non_host_shareable_type_still_fail_full_validation() {
    for (ty, read) in [
        ("array<f32,2>", "bitcast<u32>(data[0])"),
        ("bool", "select(0u,1u,data)"),
    ] {
        let source = format!(
            "@group(0)@binding(0)var<uniform> data:{ty};@group(0)@binding(1)var<storage,read_write> output:array<u32>;@compute @workgroup_size(1)fn main(){{output[0]={read};}}"
        );
        let error =
            compile_shader_module(&source, "非法Uniform.wgsl", &Default::default()).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
        assert!(error.message.contains("Naga"));
    }
}
