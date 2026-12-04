use super::*;

#[test]
fn absent_set_reset_and_delete_local_override_have_distinct_parent_semantics() {
    let interface = interface(&[("gain", Value::F32(0.5))]);
    let parent = MaterialParameterBindings::resolve(
        &interface,
        None,
        &operations(vec![set("gain", Value::F32(0.75))]),
    )
    .unwrap();
    let inherited = MaterialParameterBindings::resolve(
        &interface,
        Some(&parent),
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(inherited.allocation_key(), parent.allocation_key());
    let child = MaterialParameterBindings::resolve(
        &interface,
        Some(&parent),
        &operations(vec![set("gain", Value::F32(0.25))]),
    )
    .unwrap();
    assert_eq!(value(&interface, &child, "gain"), Value::F32(0.25));
    let deleted = MaterialParameterBindings::resolve(
        &interface,
        Some(&parent),
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(value(&interface, &deleted, "gain"), Value::F32(0.75));
    let reset_child = MaterialParameterBindings::resolve(
        &interface,
        Some(&parent),
        &operations(vec![reset("gain")]),
    )
    .unwrap();
    assert_eq!(value(&interface, &reset_child, "gain"), Value::F32(0.5));
    // Reset已经移除显式覆盖，孙层遇到新默认时不会把旧默认误当父Set。
    let updated = super::interface(&[("gain", Value::F32(0.125))]);
    let grandchild = MaterialParameterBindings::resolve(
        &updated,
        Some(&reset_child),
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(value(&updated, &grandchild, "gain"), Value::F32(0.125));
}

#[test]
fn new_program_defaults_rebind_but_parent_explicit_values_survive_canonical_reordering() {
    let old = interface(&[("z", Value::F32(0.5))]);
    let defaults =
        MaterialParameterBindings::resolve(&old, None, &MaterialParameterOverrides::default())
            .unwrap();
    let explicit = MaterialParameterBindings::resolve(
        &old,
        None,
        &operations(vec![set("z", Value::F32(0.75))]),
    )
    .unwrap();
    let next = interface(&[
        ("z", Value::F32(0.125)),
        ("中文", Value::U32(42)),
        ("a", Value::Bool(true)),
    ]);
    let rebound = MaterialParameterBindings::resolve(
        &next,
        Some(&defaults),
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(value(&next, &rebound, "z"), Value::F32(0.125));
    let inherited = MaterialParameterBindings::resolve(
        &next,
        Some(&explicit),
        &MaterialParameterOverrides::default(),
    )
    .unwrap();
    assert_eq!(value(&next, &inherited, "z"), Value::F32(0.75));
    assert_eq!(value(&next, &inherited, "中文"), Value::U32(42));
    assert_eq!(
        value(&old, &explicit, "z"),
        Value::F32(0.75),
        "旧快照保原cell"
    );
    assert_ne!(rebound.layout_digest(), defaults.layout_digest());
}

#[test]
fn removed_declaration_or_type_change_rejects_stale_set_until_explicit_reset() {
    let old = interface(&[("gain", Value::F32(0.5))]);
    let explicit = MaterialParameterBindings::resolve(
        &old,
        None,
        &operations(vec![set("gain", Value::F32(0.75))]),
    )
    .unwrap();
    let next = interface(&[("gain", Value::I32(2))]);
    assert!(matches!(
        MaterialParameterBindings::resolve(
            &next,
            Some(&explicit),
            &MaterialParameterOverrides::default()
        ),
        Err(MaterialParameterBindingError::TypeMismatch { .. })
    ));
    let reset_type = MaterialParameterBindings::resolve(
        &next,
        Some(&explicit),
        &operations(vec![reset("gain")]),
    )
    .unwrap();
    assert_eq!(value(&next, &reset_type, "gain"), Value::I32(2));
    assert!(matches!(
        MaterialParameterBindings::resolve(
            &Interface::default(),
            Some(&explicit),
            &MaterialParameterOverrides::default()
        ),
        Err(MaterialParameterBindingError::UnknownParameter { .. })
    ));
    let removed = MaterialParameterBindings::resolve(
        &Interface::default(),
        Some(&explicit),
        &operations(vec![reset("gain")]),
    )
    .unwrap();
    assert_eq!(removed, MaterialParameterBindings::default());
    assert!(
        MaterialParameterBindings::resolve(
            &Interface::default(),
            None,
            &operations(vec![reset("gain")])
        )
        .is_err()
    );
}
