use super::*;

#[test]
fn boolean_workgroup_uses_normalized_ir_and_exact_wgsl_logical_storage() {
    let declarations = [
        ("var<workgroup> value:bool;", 16),
        ("var<workgroup> value:array<bool,17>;", 80),
        ("var<workgroup> value:array<vec3<bool>,3>;", 48),
        (
            "struct S{a:bool,b:bool,c:bool,d:bool,e:bool} var<workgroup> value:S;",
            32,
        ),
        (
            "struct S{@size(16) a:bool,b:bool} var<workgroup> value:array<S,5>;",
            112,
        ),
        // 两者Naga offset=[0,1]/span=16相同，规范数组布局却分别80与112字节。
        (
            "struct S{@align(16) a:bool,b:bool} var<workgroup> value:array<S,5>;",
            80,
        ),
        (
            "struct S{a:bool,@size(15) b:bool} var<workgroup> value:array<S,5>;",
            112,
        ),
    ];
    for (declaration, expected) in declarations {
        let source =
            format!("{declaration} @compute @workgroup_size(1) fn main(){{let used=value;}}");
        let program = compile(&source);
        let entry = &program.reflection().entries[0];
        assert_eq!(
            entry.workgroup_storage_bytes,
            Some(expected),
            "{declaration}"
        );
        assert!(
            !entry.workgroup_storage_overridable,
            "已解析bool规范布局不能假称override未特化"
        );
    }
}

#[test]
fn unused_boolean_workgroup_does_not_block_known_entry_layout() {
    let program = compile(
        "var<workgroup> live:u32; var<workgroup> dead:array<bool,100>; fn unused(){dead[0]=true;} @compute @workgroup_size(1) fn main(){live=1u;}",
    );
    assert_eq!(
        program.reflection().entries[0].workgroup_storage_bytes,
        Some(16)
    );
}
#[test]
fn workgroup_storage_rounds_each_statically_used_variable_not_whole_module_union() {
    let source = r#"
var<workgroup> small:u32;
var<workgroup> vector:vec3<f32>;
var<workgroup> unused:array<u32,100>;
fn helper(){vector=vec3<f32>(1.0);}
fn dead(){unused[0]=1u;}
@compute @workgroup_size(1) fn first(){small=1u;helper();}
@compute @workgroup_size(1) fn second(){small=1u;}
@compute @workgroup_size(1) fn empty(){}
"#;
    let program = compile(source);
    let entries = &program.reflection().entries;
    assert_eq!(entries[0].workgroup_storage_bytes, Some(32));
    assert_eq!(entries[1].workgroup_storage_bytes, Some(16));
    assert_eq!(entries[2].workgroup_storage_bytes, Some(0));
}
#[test]
fn override_pending_storage_is_none_until_real_specialization_resolves_size() {
    let source = "override WIDTH:u32=3u; var<workgroup> tile:array<vec3<f32>,WIDTH>; @compute @workgroup_size(1) fn main(){tile[0]=vec3<f32>(1.0);}";
    let program = compile(source);
    assert_eq!(
        program.reflection().entries[0].workgroup_storage_bytes,
        None
    );
    let p = specialize_shader_module(
        &program,
        "main",
        &[ShaderModuleOverrideValue {
            selector: ShaderModuleOverrideSelector::Name("WIDTH".into()),
            value: ShaderModuleScalarValue::U32(5),
        }],
        Default::default(),
    )
    .unwrap();
    assert_eq!(p.reflection().entries[0].workgroup_storage_bytes, Some(80));
    assert!(!p.reflection().entries[0].workgroup_storage_overridable);
}
