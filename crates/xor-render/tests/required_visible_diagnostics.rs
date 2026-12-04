//! 公有诊断类型的真实 serde 消费；不冒充设备创建或最终身份发布证明。
use serde_json::{json, Value};
use xor_render::production::SceneProgramDiagnostics;

const REQUIRED: [&str; 7] = [
    "required_visible_prepared_pipelines",
    "required_visible_pipeline_limit",
    "required_visible_frame_created_pipelines",
    "required_visible_frame_factory_cpu_ns",
    "required_visible_creation_attempts",
    "required_visible_total_factory_cpu_ns",
    "required_visible_compilation_failures",
];

// 原十字段历史报告；optional 已到 128，不借新 required 字段解释旧数值。
fn historical() -> Value {
    json!({
        "recorded": true,
        "prepared_pipelines": 128,
        "pipeline_limit": 128,
        "prepared_family_mask": 31,
        "frame_created_pipelines": 3,
        "frame_preparation_cpu_ns": 123,
        "creation_attempts": 9,
        "total_preparation_cpu_ns": 456,
        "budget_rejections": 2,
        "compilation_failures": 1
    })
}

fn roundtrip(raw: Value) -> Value {
    let report: SceneProgramDiagnostics = serde_json::from_value(raw).unwrap();
    serde_json::to_value(report).unwrap()
}

#[test]
fn historical_optional_diagnostics_keep_exact_legacy_fields() {
    let old = historical();
    let report = roundtrip(old.clone());
    for (key, value) in old.as_object().unwrap() {
        assert_eq!(&report[key], value, "历史 optional 字段 {key}");
    }
}

#[test]
fn required_visible_diagnostics_default_missing_historical_counters_to_zero() {
    let report = roundtrip(historical());
    for key in REQUIRED {
        assert_eq!(report.get(key), Some(&json!(0)), "新通道必须显式记录 {key}");
    }
}

#[test]
fn required_visible_and_optional_diagnostics_roundtrip_as_distinct_channels() {
    for width in [4_u32, 8] {
        let mut raw = historical();
        let values = [u64::from(width), u64::from(width), 0, 11, 2, 33, 1];
        for (key, value) in REQUIRED.into_iter().zip(values) {
            raw[key] = json!(value);
        }
        // Direct为加性通道：旧17值完全保持；历史缺失仅表示未报告，不证明零创建。
        let mut expected = raw.clone();
        for (key, value) in [
            ("required_direct_recorded", json!(false)),
            ("required_direct_prepared_mask", json!(0)),
            ("required_direct_prepared_pipelines", json!(0)),
            ("required_direct_pipeline_limit", json!(0)),
            ("required_direct_frame_created_mask", json!(0)),
            ("required_direct_frame_created_pipelines", json!(0)),
            ("required_direct_frame_factory_cpu_ns", json!(0)),
            ("required_direct_creation_attempts", json!(0)),
            ("required_direct_total_factory_cpu_ns", json!(0)),
            ("required_direct_compilation_failures", json!(0)),
        ] {
            expected[key] = value;
        }
        assert_eq!(roundtrip(raw), expected);
    }
}

#[test]
fn malformed_required_visible_counter_types_are_not_silently_discarded() {
    for key in REQUIRED {
        for invalid in [json!(-1), json!(true), json!("4")] {
            let mut raw = historical();
            raw[key] = invalid;
            assert!(
                serde_json::from_value::<SceneProgramDiagnostics>(raw).is_err(),
                "required 字段 {key} 不能被当成未知历史字段跳过"
            );
        }
    }
}
