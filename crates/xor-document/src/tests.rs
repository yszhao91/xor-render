//! 验证真实Schema/身份/版本/引用/提交合同；不把模板数当领域执行数。
use super::*;
use serde_json::{Value, json};
use std::path::Path;
fn text(v: &Value) -> String {
    serde_json::to_string(v).unwrap()
}

#[test]
fn native_types_have_unique_aliases_and_source_writers_round_trip() {
    assert_eq!(catalog().len(), 33);
    assert_eq!(NativeKind::ALL.len(), 33);
    let mut all = std::collections::BTreeSet::new();
    for info in catalog() {
        for suffix in std::iter::once(&info.suffix).chain(&info.aliases) {
            assert!(all.insert(suffix));
            assert_eq!(
                kind_for_path(Path::new(&format!("文件{}", suffix.to_ascii_uppercase()))),
                Some(info.id)
            );
        }
        if info.id.is_source() {
            let a = create_source(info.id, "新文档").unwrap();
            let b = create_source(info.id, "新文档").unwrap();
            let value = validate_source(info.id, &a).unwrap();
            assert_ne!(
                value["document_id"],
                validate_source(info.id, &b).unwrap()["document_id"]
            );
            assert_eq!(prepare_source_save(info.id, &a, Some(&a)).unwrap(), a);
            let mut edit = value.clone();
            edit["name"] = "已修改".into();
            let saved = prepare_source_save(info.id, &(text(&edit) + "\n"), Some(&a)).unwrap();
            assert_eq!(validate_source(info.id, &saved).unwrap()["revision"], 1);
            assert!(validate_source(info.id, "").is_err());
            edit["schema_version"] = 99.into();
            assert!(validate_source(info.id, &(text(&edit) + "\n")).is_err());
        }
    }
}
#[test]
fn malformed_identity_unknown_fields_capabilities_and_wrong_kind_are_rejected() {
    let original = create_source(NativeKind::Material, "材质").unwrap();
    let value = validate_source(NativeKind::Material, &original).unwrap();
    for (field, wrong) in [
        ("document_id", json!(uuid::Uuid::nil())),
        ("required_capabilities", json!({"other.plugin":1})),
        ("unexpected", json!(true)),
    ] {
        let mut bad = value.clone();
        bad[field] = wrong;
        assert!(
            validate_source(NativeKind::Material, &text(&bad)).is_err(),
            "{field}"
        );
    }
    let mut bad = value.clone();
    bad["payload"]["roughness"] = 2.into();
    assert!(validate_source(NativeKind::Material, &text(&bad)).is_err());
    bad = value.clone();
    bad["payload"]["plugin_field"] = 1.into();
    assert!(validate_source(NativeKind::Material, &text(&bad)).is_err());
    bad = value;
    bad["document_id"] = json!(uuid::Uuid::new_v4());
    assert!(prepare_source_save(NativeKind::Material, &text(&bad), Some(&original)).is_err());
    assert!(validate_source(NativeKind::Texture, &original).is_err());
}
#[test]
fn missing_refs_cycles_and_invalid_table_cells_are_rejected() {
    let make = |kind| validate_source(kind, &create_source(kind, "测试").unwrap()).unwrap();
    let mut value = make(NativeKind::Texture);
    value["payload"]["source"] = "missing".into();
    assert!(validate_source(NativeKind::Texture, &text(&value)).is_err());
    let mut value = make(NativeKind::Generator);
    value["payload"]["nodes"] = json!([{"id":"a","operation":"add","parameters":{}},{"id":"b","operation":"add","parameters":{}}]);
    value["payload"]["edges"] = json!([{"from":"a","output":"x","to":"b","input":"x"},{"from":"b","output":"x","to":"a","input":"x"}]);
    assert!(validate_source(NativeKind::Generator, &text(&value)).is_err());
    value["payload"]["edges"].as_array_mut().unwrap().pop();
    validate_source(NativeKind::Generator, &text(&value)).unwrap();
    let mut value = make(NativeKind::Table);
    value["payload"] = json!({"columns":[{"id":"amount","name":"数量","type":"number","unit":"个"}],"rows":[{"id":"row_a","values":{"amount":"bad"}}]});
    assert!(validate_source(NativeKind::Table, &text(&value)).is_err());
    value["payload"]["rows"] = json!([{"id":"row_a","values":{"amount":3}}]);
    validate_source(NativeKind::Table, &text(&value)).unwrap();
    value["payload"]["rows"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"row_a","values":{"amount":4}}));
    assert!(validate_source(NativeKind::Table, &text(&value)).is_err());
}
#[test]
fn dependencies_preserve_original_author_identity_and_require_pinned_revision() {
    let mut value = validate_source(
        NativeKind::Assembly,
        &create_source(NativeKind::Assembly, "装配").unwrap(),
    )
    .unwrap();
    value["dependencies"] = json!([{"id":"part", "document_id":"document-legacy-cad-identity", "uri":"parts/pump.xm", "document_type":"xor.model", "revision_policy":"pinned", "revision":7}]);
    validate_source(NativeKind::Assembly, &text(&value)).unwrap();
    value["dependencies"][0]
        .as_object_mut()
        .unwrap()
        .remove("revision");
    assert!(validate_source(NativeKind::Assembly, &text(&value)).is_err());
    value["dependencies"][0]["revision_policy"] = "latest".into();
    value["dependencies"][0]["document_id"] = value["document_id"].clone();
    assert!(validate_source(NativeKind::Assembly, &text(&value)).is_err());
}
#[test]
fn event_journal_accepts_late_occurrence_but_preserves_append_order_and_original_lines() {
    let initial = create_source(NativeKind::Events, "施工实绩").unwrap();
    let event_id = uuid::Uuid::new_v4();
    let event = json!({"event_id":event_id,"sequence":1,"occurred_at":100,"received_at":200,
        "target":"wall_1","kind":"progress","values":{"complete":0.5},"corrects_event_id":null});
    let first = initial.clone() + &text(&event) + "\n";
    let crlf = initial.clone() + &text(&event) + "\r\n";
    let saved = prepare_source_save(NativeKind::Events, &crlf, Some(&initial)).unwrap();
    assert!(saved.ends_with(&(text(&event) + "\r\n")));
    assert!(prepare_source_save(NativeKind::Events, &first, Some(&crlf)).is_err());
    assert!(validate_source(NativeKind::Events, first.trim_end()).is_err());
    validate_source(NativeKind::Events, &first).unwrap();
    let correction = json!({"event_id":uuid::Uuid::new_v4(),"sequence":2,"occurred_at":90,"received_at":300,
        "target":"wall_1","kind":"correction","values":{"complete":0.4},"corrects_event_id":event_id});
    let next = first.clone() + &text(&correction) + "\n";
    prepare_source_save(NativeKind::Events, &next, Some(&first)).unwrap();
    assert!(prepare_source_save(NativeKind::Events, &initial, Some(&first)).is_err());
    assert!(validate_source(NativeKind::Events, &(first.clone() + &text(&event) + "\n")).is_err());
}
