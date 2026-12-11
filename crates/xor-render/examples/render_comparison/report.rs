//! 原生窗口主机计时；没有PresentMon证据时不冒称实际显示帧率。
use serde::Serialize;
#[derive(Serialize)]
pub(crate) struct Sample {
    pub index: u64,
    pub since_start_ms: f64,
    pub interval_ms: f64,
    pub acquire_ms: f64,
    pub encode_ms: f64,
    pub submit_ms: f64,
    pub present_api_ms: f64,
}
