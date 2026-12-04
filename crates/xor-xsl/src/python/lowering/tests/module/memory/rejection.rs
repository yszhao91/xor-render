use super::*;
#[test]
fn invalid_pointer_atomic_types_and_private_nonconstructible_initializers_are_rejected() {
    for declaration in [
        "value:atomic[f32]=workgroup()",
        "value:ptr[\"invalid\",u32]=private()",
        "value:ptr[\"uniform\",u32,\"read_write\"]=private()",
        "value:atomic[u32]=private()",
        "value:u32=private(time_seconds())",
    ] {
        let source =
            format!("{declaration}\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    pass");
        assert!(compile_python_module(&source, "非法内存.xsl", &Default::default()).is_err());
    }
}
#[test]
fn readonly_store_atomic_plain_access_and_temporary_addresses_are_rejected() {
    for statement in [
        "store(address_of(readonly[0]),u32(1))",
        "pointer=address_of(u32(1))",
        "value=counter",
        "store(address_of(counter),u32(1))",
        "value=load(address_of(counter))",
        "atomic_add(address_of(readonly[0]),u32(1))",
    ] {
        let source = format!(
            "readonly:array[u32]=storage(group=0,binding=0,access=\"read\")\ncounter:atomic[u32]=workgroup()\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    {statement}"
        );
        assert!(
            compile_python_module(&source, "只读.xsl", &Default::default()).is_err(),
            "{source}"
        );
    }
}
#[test]
fn global_must_precede_use_assignment_and_never_conflict_with_parameters() {
    for body in [
        "    value=counter\n    global counter",
        "    counter=u32(2)\n    global counter",
        "    global missing",
    ] {
        let source = format!(
            "counter:u32=private()\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n{body}"
        );
        let e = compile_python_module(&source, "全局.xsl", &Default::default()).unwrap_err();
        assert!(e.message.contains("global"), "{e}");
    }
    reject(
        "counter:u32=private()\ndef helper(counter:u32)->None:\n    global counter\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    helper(u32(1))",
        "global",
    );
}
#[test]
fn pointer_rebind_return_and_cross_block_escape_do_not_fake_copyable_values() {
    for body in [
        "    value=u32(1)\n    p=address_of(value)\n    p=address_of(value)",
        "    value=u32(1)\n    if True:\n        p=address_of(value)\n    store(p,u32(2))",
    ] {
        let source = format!("@compute(workgroup_size=(1,1,1))\ndef main()->None:\n{body}");
        assert!(compile_python_module(&source, "pointer-scope.xsl", &Default::default()).is_err());
    }
}
#[test]
fn valid_storage_pointer_helper_is_an_explicit_shared_backend_gap_not_value_copy() {
    let source = "data:array[u32]=storage(group=0,binding=0,access=\"read_write\")\ndef helper(p:ptr[\"storage\",u32,\"read_write\"])->None:\n    store(p,u32(1))\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    helper(address_of(data[0]))";
    let lowered = crate::python::lower_shader_module(source, "storage-pointer.xsl").unwrap();
    assert!(lowered.wgsl.contains("ptr<storage,u32,read_write>"));
    let error =
        compile_python_module(source, "storage-pointer.xsl", &Default::default()).unwrap_err();
    assert!(
        error.message.contains("Storage") && error.message.contains("passed into functions"),
        "{error}"
    );
}

#[test]
fn user_load_helper_side_effects_are_not_silently_replaced_by_pointer_dereference() {
    let prefix = r#"
class Item:
    value:u32
calls:u32=private()
state:Item=private()
output_values:array[u32]=storage(group=0,binding=0,access="read_write")
def load(pointer:ptr["private",Item])->Item:
    global calls
    calls+=u32(1)
    return Item(u32(17))
@compute(workgroup_size=(1,1,1))
def main()->None:
"#;
    compile(&format!(
        "{prefix}    value=load(address_of(state))\n    output_values[0]=value.value\n    output_values[1]=calls\n"
    ));
    let error = compile_python_module(
        &format!("{prefix}    load(address_of(state)).value=u32(9)\n"),
        "helper-load.xsl",
        &Default::default(),
    )
    .unwrap_err();
    assert!(error.message.contains("临时值"), "{error}");
}
