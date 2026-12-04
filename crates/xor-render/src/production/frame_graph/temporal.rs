//! 上一帧输入、当前候选与视图参数的真实票据目录；不虚构编码时未知的旧快照。
pub(super) mod access;
mod api;
pub(super) mod color;
pub use color::{
    TemporalColorGraphFormat, TemporalColorGraphLayout, TemporalColorGraphSources,
    TemporalColorGraphTexture,
};
#[cfg(test)]
mod tests;
mod validation;

/// 实际分配身份及完整逻辑容量；GPU所有者和配对费用仍由原Temporal计划保留。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemporalGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub usage: TemporalGraphBufferUsage,
}

/// 与真实创建描述对应的用途，不把Attributes当前顶点输入伪装为Storage。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalGraphBufferUsage {
    StorageCopySourceDestination,
    StorageCopyDestination,
    UniformCopyDestination,
    /// 不可变映射初始化的Uniform，实际descriptor不含COPY_DST。
    Uniform,
}

/// 已联合准入的新资源。candidate/input/view_uniform固定顺序，无motion时为空。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemporalGraphLayout {
    storage: bool,
    active_view_mask: u32,
    owned: Option<[TemporalGraphBuffer; 3]>,
    capture_params: Option<TemporalGraphBuffer>,
}
