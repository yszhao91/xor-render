//! 同体公有serde合同；旧版本可编译，缺新字段是行为期待，不是缺API编译红。
use xor_render::production::ProductionFrameDiagnostics;

#[test]
fn upload_timeline_new_instance_reports_allocated_zero() {
    let value = serde_json::to_value(ProductionFrameDiagnostics::default()).unwrap();
    assert_eq!(value["upload_index"], 0);
}

#[test]
fn upload_timeline_legacy_missing_index_stays_unknown() {
    let mut value = serde_json::to_value(ProductionFrameDiagnostics::default()).unwrap();
    value.as_object_mut().unwrap().remove("upload_index");
    let restored: ProductionFrameDiagnostics = serde_json::from_value(value).unwrap();
    let value = serde_json::to_value(restored).unwrap();
    assert!(value["upload_index"].is_null(), "旧缺失不能冒充已知零跨度");
}

#[test]
fn upload_timeline_present_invalid_type_is_not_ignored() {
    let mut value = serde_json::to_value(ProductionFrameDiagnostics::default()).unwrap();
    value["upload_index"] = serde_json::json!("not-an-upload-index");
    assert!(serde_json::from_value::<ProductionFrameDiagnostics>(value).is_err());
}
