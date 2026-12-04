//! 查询槽与元数据共同存活；初始化、编码、回读分别归属其它叶。
use crate::production::{
    EnvironmentBatchTiming, GpuFrameTiming, GpuTimingCoverage, GpuUploadWork, ProductionPass,
};
use std::sync::{Arc, atomic::AtomicU8};

pub(in crate::canvas_wgpu::scene) struct GpuFrameTimer {
    pub(super) timeline_domain: u64,
    pub(super) query_set: Option<wgpu::QuerySet>,
    pub(super) resolve_buffer: Option<wgpu::Buffer>,
    pub(super) readback_slots: Vec<ReadbackSlot>,
    pub(super) active_slot: Option<usize>,
    pub(super) next_slot: usize,
    pub(super) timestamp_period_ns: f32,
    pub(super) completed: Vec<GpuFrameTiming>,
    pub(super) coverage: GpuTimingCoverage,
    #[cfg(test)]
    pub(super) environment_stage_timing: bool,
}

pub(super) struct ReadbackSlot {
    pub(super) buffer: wgpu::Buffer,
    pub(super) mapping: Option<Arc<AtomicU8>>,
    pub(super) frame_index: u64,
    pub(super) environment_batch: Option<EnvironmentBatchTiming>,
    pub(super) upload_work: Option<GpuUploadWork>,
    pub(super) passes: Vec<ProductionPass>,
    pub(super) kernels: Vec<super::kernels::KernelRecord>,
}
