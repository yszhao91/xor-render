//! 可核对同owner时间轴上查询跨度，不能跨设备/时序域拼接毫秒。

/// 原始GPU时间戳边界；CPU时钟和呈现时间不在此合同中。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GpuTimestampSpan {
    /// 同一renderer的两个查询器共享域；不是GPU型号或物理设备UUID。
    pub timeline_domain: u64,
    pub begin_ticks: u64,
    pub end_ticks: u64,
    pub timestamp_period_ns: f32,
}
