//! 完成延迟与CPU/GPU分开报告；离屏吞吐和GPU等效FPS均不是显示器呈现FPS。
use super::frame_statistics::distribution;
use serde::Serialize;
use serde_json::{json, Value};
use xor_render::production::GpuFrameTiming;

#[derive(Serialize)]
pub(crate) struct Sample {
    pub frame_index: u64,
    pub encode_ms: f64,
    pub submit_ms: f64,
    pub wait_ms: f64,
    pub completion_ms: f64,
    pub gpu_encoded_ms: f64,
    pub gpu: Option<GpuFrameTiming>,
}

pub(crate) fn summarize(samples: &[Sample], seconds: f64) -> Value {
    let mut passes = std::collections::BTreeMap::<String, Vec<f64>>::new();
    for s in samples {
        if let Some(gpu) = &s.gpu {
            for pass in &gpu.passes {
                passes
                    .entry(format!("{:?}", pass.pass))
                    .or_default()
                    .push(pass.duration_ms);
            }
        }
    }
    json!({"measured_frames":samples.len(),"elapsed_seconds":seconds,
        "serial_completed_throughput_fps":samples.len() as f64/seconds,
        "encode_ms":distribution(samples.iter().map(|s|s.encode_ms).collect()),
        "submit_ms":distribution(samples.iter().map(|s|s.submit_ms).collect()),
        "wait_ms":distribution(samples.iter().map(|s|s.wait_ms).collect()),
        "completion_ms":distribution(samples.iter().map(|s|s.completion_ms).collect()),
        "gpu_encoded_ms":distribution(samples.iter().map(|s|s.gpu_encoded_ms).collect()),
        "gpu_pass_ms":passes.into_iter().map(|(k,v)|(k,distribution(v))).collect::<std::collections::BTreeMap<_,_>>(),
        "scope":"Release、固定场景、每帧真实提交并等待GPU完成；含计时探针/等待/统计开销，无窗口Surface或VSync，不代表显示FPS"})
}
