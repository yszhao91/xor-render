use super::*;

#[test]
fn unknown_wrong_type_invalid_values_and_duplicate_names_are_never_silently_discarded() {
    let interface = interface(&[("gain", Value::F32(0.5))]);
    for operation in [
        set("unknown", Value::F32(0.5)),
        reset("unknown"),
        set("gain", Value::I32(1)),
    ] {
        assert!(
            MaterialParameterBindings::resolve(&interface, None, &operations(vec![operation]))
                .is_err()
        );
    }
    assert!(MaterialParameterOverrides::new(vec![set("gain", Value::F32(f32::NAN))]).is_err());
    assert!(MaterialParameterOverrides::new(vec![reset("bad\nname")]).is_err());
    assert!(
        MaterialParameterOverrides::new(vec![reset("gain"), set("gain", Value::F32(1.))]).is_err()
    );
}

#[test]
fn serde_override_operations_preserve_bits_and_reject_unknown_fields_and_types() {
    let source = operations(vec![set("中文", Value::F32(-0.0)), reset("gain")]);
    let json = serde_json::to_string(&source).unwrap();
    let restored: MaterialParameterOverrides = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, source);
    for json in [
        r#"[{"op":"set","name":"gain","value":{"type":"f32","value":1.0},"extra":0}]"#,
        r#"[{"op":"inherit","name":"gain"}]"#,
        r#"[{"op":"reset","name":"gain"},{"op":"reset","name":"gain"}]"#,
        r#"[{"op":"set","name":"gain","value":{"type":"bool","value":1}}]"#,
    ] {
        assert!(
            serde_json::from_str::<MaterialParameterOverrides>(json).is_err(),
            "{json}"
        );
    }
}

#[test]
fn thirty_two_entries_are_valid_and_thirty_third_is_rejected_before_its_content() {
    let entries: Vec<_> = (0..32).map(|i| reset(&format!("p{i}"))).collect();
    let source = operations(entries);
    let json = serde_json::to_string(&source).unwrap();
    assert_eq!(
        serde_json::from_str::<MaterialParameterOverrides>(&json)
            .unwrap()
            .len(),
        32
    );
    let oversized = format!("{}, INVALID_TAIL]", json.trim_end_matches(']'));
    let error = serde_json::from_str::<MaterialParameterOverrides>(&oversized).unwrap_err();
    assert!(
        error.to_string().contains("32"),
        "先拒容量而非解析第33个非法token：{error}"
    );
    let too_many: Vec<_> = (0..33).map(|i| reset(&format!("p{i}"))).collect();
    assert!(matches!(
        MaterialParameterOverrides::new(too_many),
        Err(MaterialParameterBindingError::TooManyOverrides { count: 33 })
    ));
}
