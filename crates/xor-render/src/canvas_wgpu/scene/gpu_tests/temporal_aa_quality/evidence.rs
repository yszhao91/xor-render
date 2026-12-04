//! 自包含实际raw bank，保留失败原件；JSON只描述来源，不替代GPU输出。
use super::*;
pub(super) fn json(label: &str, value: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
pub(super) fn save(label: &str, capture: &capture::Capture) {
    let mut bytes = Vec::new();
    let mut directory = Vec::new();
    for (role, raw) in [
        ("rgba", &capture.rgba),
        ("current_hdr_rgba16f", &capture.current),
        ("candidate_hdr_rgba16f", &capture.candidate),
        ("depth_r32f", &capture.depth),
        ("id_r32u", &capture.id),
        ("motion_rgba16f", &capture.motion),
        ("predicted_previous_depth_r32f", &capture.predicted),
        ("reactive_r8", &capture.reactive),
        ("reactive_4samples_rgba16f", &capture.samples),
    ] {
        directory.push(serde_json::json!({"role":role,"offset":bytes.len(),"bytes":raw.len()}));
        bytes.extend_from_slice(raw);
    }
    let metadata = serde_json::to_vec(&serde_json::json!({"extent":capture.extent,
        "submission_sequence":capture.submission,"bank":directory,"hdr_storage_divisor":64,
        "reference":"独立高分辨率生产GPU栅格，CPU f64 box平均；没有复制TAA公式"}))
    .unwrap();
    let mut raw = b"XORTAA01".to_vec();
    raw.extend_from_slice(&(metadata.len() as u64).to_le_bytes());
    raw.extend(metadata);
    raw.extend(bytes);
    super::super::image::save(label, "taa", &raw);
}
