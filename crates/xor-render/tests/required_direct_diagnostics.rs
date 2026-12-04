//! 公有旧serde入口同体；手列字段，不以新增Rust字段缺API当Before红。
use xor_render::production::SceneProgramDiagnostics;
fn old() -> serde_json::Value {
    serde_json::json!({
    "recorded":true,"prepared_pipelines":3,"pipeline_limit":128,"prepared_family_mask":2,
    "frame_created_pipelines":1,"frame_preparation_cpu_ns":11,"creation_attempts":2,
    "total_preparation_cpu_ns":19,"budget_rejections":1,"compilation_failures":0,
    "required_visible_prepared_pipelines":4,"required_visible_pipeline_limit":4,
    "required_visible_frame_created_pipelines":4,"required_visible_frame_factory_cpu_ns":7,
    "required_visible_creation_attempts":1,"required_visible_total_factory_cpu_ns":7,
    "required_visible_compilation_failures":0})
}
#[test]
fn original_optional_and_visible_values_remain_unchanged() {
    let original = old();
    let decoded: SceneProgramDiagnostics = serde_json::from_value(original.clone()).unwrap();
    let out = serde_json::to_value(decoded).unwrap();
    for (key, value) in original.as_object().unwrap() {
        assert_eq!(&out[key], value);
    }
}
#[test]
fn historical_direct_absence_is_explicitly_unreported_not_a_zero_creation_claim() {
    let decoded: SceneProgramDiagnostics = serde_json::from_value(old()).unwrap();
    let out = serde_json::to_value(decoded).unwrap();
    assert_eq!(out["required_direct_recorded"], false);
    assert_eq!(out["required_direct_prepared_mask"], 0);
}
#[test]
fn direct_report_roundtrips_separately_from_optional_and_visible() {
    let mut original = old();
    for (key, value) in [
        ("required_direct_recorded", serde_json::json!(true)),
        ("required_direct_prepared_mask", serde_json::json!(9)),
        ("required_direct_prepared_pipelines", serde_json::json!(4)),
        ("required_direct_pipeline_limit", serde_json::json!(8)),
        ("required_direct_frame_created_mask", serde_json::json!(1)),
        (
            "required_direct_frame_created_pipelines",
            serde_json::json!(2),
        ),
        (
            "required_direct_frame_factory_cpu_ns",
            serde_json::json!(31),
        ),
        ("required_direct_creation_attempts", serde_json::json!(2)),
        (
            "required_direct_total_factory_cpu_ns",
            serde_json::json!(59),
        ),
        ("required_direct_compilation_failures", serde_json::json!(1)),
    ] {
        original[key] = value;
    }
    let decoded: SceneProgramDiagnostics = serde_json::from_value(original.clone()).unwrap();
    let out = serde_json::to_value(decoded).unwrap();
    for (key, value) in original.as_object().unwrap() {
        assert_eq!(&out[key], value);
    }
}
#[test]
fn direct_invalid_numeric_or_boolean_types_cannot_be_silently_ignored() {
    for (key, bad) in [
        ("required_direct_recorded", serde_json::json!(0)),
        ("required_direct_prepared_mask", serde_json::json!(true)),
        ("required_direct_frame_created_mask", serde_json::json!(256)),
        ("required_direct_pipeline_limit", serde_json::json!(-1)),
        (
            "required_direct_frame_factory_cpu_ns",
            serde_json::json!(1.5),
        ),
    ] {
        let mut value = old();
        value[key] = bad;
        assert!(
            serde_json::from_value::<SceneProgramDiagnostics>(value).is_err(),
            "{key}"
        );
    }
}
