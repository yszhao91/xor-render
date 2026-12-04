//! 首层HLOD生产事实；不是代理质量/节省时间或分区流送统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HlodFrameDiagnostics {
    pub recorded: bool,
    pub authored_group_count: u32,
    /// 本帧有获准的Visibility/LOD路径；弱设备保持fine而非伪GPU代替。
    pub gpu_consumer_available: bool,
    pub proxy_view_cut_count: u32,
    pub conservative_group_count: u32,
    /// 原visibility账本实际持有的CPU派生小目录逻辑费用，不是GPU显存或RSS。
    pub cpu_source_metadata_bytes: u64,
    pub frame_catalog_copy_bytes: u64,
}
