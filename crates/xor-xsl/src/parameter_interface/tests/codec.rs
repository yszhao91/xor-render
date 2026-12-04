use super::*;
use MaterialParameterValue as Value;

#[test]
fn all_typed_tags_roundtrip_without_losing_bits_or_unicode_names() {
    let values = [
        Value::Bool(true),
        Value::I32(i32::MIN),
        Value::U32(u32::MAX),
        Value::F32(-0.0),
        Value::Vec2([1.0, -0.0]),
        Value::Vec3([f32::MAX, 0.0, -1.0]),
        Value::Vec4([1.0, 2.0, 3.0, 4.0]),
    ];
    let directory = interface(
        values
            .into_iter()
            .enumerate()
            .map(|(index, value)| declaration(&format!("中文参数{index}"), value))
            .collect(),
    );
    let wire = serde_json::to_string(&directory).unwrap();
    let restored: MaterialParameterInterface = serde_json::from_str(&wire).unwrap();
    assert_eq!(directory, restored);
    assert_eq!(directory.canonical_digest(), restored.canonical_digest());
    assert_eq!(
        restored.get("中文参数3").unwrap().default_cell()[0],
        0x8000_0000
    );
}

#[test]
fn tag_and_payload_order_are_independent_but_not_coerced() {
    let first: Value = serde_json::from_str(r#"{"type":"i32","value":-2147483648}"#).unwrap();
    let second: Value = serde_json::from_str(r#"{"value":-2147483648,"type":"i32"}"#).unwrap();
    assert_eq!(first, second);
    assert_eq!(second, Value::I32(i32::MIN));
    let vector: Value = serde_json::from_str(r#"{"value":[-0.0,1.0],"type":"vec2"}"#).unwrap();
    assert_eq!(vector.to_cell().unwrap(), [0x8000_0000, 0x3f80_0000, 0, 0]);
}

#[test]
fn illegal_tags_types_ranges_extra_fields_and_duplicate_fields_are_rejected() {
    for wire in [
        r#"{"type":"bool","value":2}"#,
        r#"{"type":"bool","value":0}"#,
        r#"{"type":"i32","value":1.0}"#,
        r#"{"type":"i32","value":2147483648}"#,
        r#"{"type":"u32","value":-1}"#,
        r#"{"type":"u32","value":4294967296}"#,
        r#"{"type":"f32","value":true}"#,
        r#"{"type":"f32","value":1e100}"#,
        r#"{"type":"vec2","value":[1.0]}"#,
        r#"{"type":"vec3","value":[1.0,2.0,3.0,4.0]}"#,
        r#"{"type":"vec2","value":[1.0,1e100]}"#,
        r#"{"type":"vec2","value":[true,1.0]}"#,
        r#"{"type":"mat2","value":[1.0,0.0,0.0,1.0]}"#,
        r#"{"type":"f32","value":1.0,"other":false}"#,
        r#"{"type":"f32","type":"f32","value":1.0}"#,
        r#"{"type":"f32","value":1.0,"value":2.0}"#,
    ] {
        assert!(serde_json::from_str::<Value>(wire).is_err(), "{wire}");
    }
}

#[test]
fn bounded_reader_rejects_fifth_vector_component_before_decoding_it() {
    let incomplete_fifth = r#"{"value":[1,2,3,4,{"unclosed": "#;
    let error = serde_json::from_str::<Value>(incomplete_fifth)
        .unwrap_err()
        .to_string();
    assert!(error.contains("最多4个分量"), "{error}");
}

#[test]
fn bounded_reader_accepts_32_and_rejects_33_before_decoding_extra_declaration() {
    let full = interface(
        (0..32)
            .map(|index| declaration(&format!("p{index}"), Value::Bool(true)))
            .collect(),
    );
    let wire = serde_json::to_string(&full).unwrap();
    assert_eq!(
        serde_json::from_str::<MaterialParameterInterface>(&wire).unwrap(),
        full
    );
    let extra_incomplete = format!("{},{{\"name\":", wire.strip_suffix(']').unwrap());
    let error = serde_json::from_str::<MaterialParameterInterface>(&extra_incomplete)
        .unwrap_err()
        .to_string();
    assert!(error.contains("最多32项"), "{error}");
}

#[test]
fn names_are_checked_before_default_and_duplicates_are_not_overwritten() {
    let incomplete_default = format!("[{{\"name\":\"{}\",\"default\":", "a".repeat(65));
    let error = serde_json::from_str::<MaterialParameterInterface>(&incomplete_default)
        .unwrap_err()
        .to_string();
    assert!(error.contains("最多64个UTF-8字节"), "{error}");
    let duplicate = r#"[{"name":"同名","default":{"type":"bool","value":true}},{"name":"同名","default":{"type":"bool","value":false}}]"#;
    assert!(
        serde_json::from_str::<MaterialParameterInterface>(duplicate)
            .unwrap_err()
            .to_string()
            .contains("名称重复")
    );
    let long_unicode_name = "风".repeat(22);
    for invalid_name in ["", "a\n", "a\0", long_unicode_name.as_str()] {
        let wire = format!(
            "[{{\"name\":{},\"default\":{{\"type\":\"bool\",\"value\":true}}}}]",
            serde_json::to_string(invalid_name).unwrap()
        );
        assert!(serde_json::from_str::<MaterialParameterInterface>(&wire).is_err());
    }
}
