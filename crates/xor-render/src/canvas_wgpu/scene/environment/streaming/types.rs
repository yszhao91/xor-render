//! 固定分帧额度与纯计划快照；数值是工作计数或Copy事件字节，不承诺毫秒。
use super::super::recipes::RecipePlan;
use crate::canvas_wgpu::uploads::EnvironmentReplaySnapshot;

pub(in crate::canvas_wgpu::scene::environment) const SOURCE_COPY_QUOTA: u64 = 8 * 1024 * 1024;
pub(in crate::canvas_wgpu::scene::environment) const FRAME_EVALUATION_QUOTA: u64 = 4 * 1024 * 1024;
pub(in crate::canvas_wgpu::scene::environment) const TOTAL_EVALUATION_QUOTA: u64 =
    192 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu::scene::environment) struct BoundedQuota {
    pub source_copy_bytes: u64,
    pub frame_evaluations: u64,
}

impl Default for BoundedQuota {
    fn default() -> Self {
        Self {
            source_copy_bytes: SOURCE_COPY_QUOTA,
            frame_evaluations: FRAME_EVALUATION_QUOTA,
        }
    }
}

/// 只记录已真实完成的前缀；Pending包括已提交尚未poll，不按等待时长猜完成。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::environment) struct CandidateProgressSnapshot {
    pub source_rows_completed: u32,
    pub recipe_prefix_completed: usize,
    pub batch_pending: bool,
}

/// 源行批与Compute批严格分离；recipe索引指向完整参数slab，不能局部重编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::environment) enum BatchRange {
    SourceRows { origin_y: u32, row_count: u32 },
    Recipes { start: usize, end: usize },
}

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene::environment) struct BatchPlan {
    pub range: BatchRange,
    pub source_copy_bytes: u64,
    pub staging_bytes: u64,
    pub evaluation_count: u64,
    pub recipe_count: u32,
}

/// 计划固定一次完成/重放快照；无GPU创建、队列等待或状态变更。
pub(in crate::canvas_wgpu::scene::environment) struct BatchInputs<'a> {
    pub progress: CandidateProgressSnapshot,
    pub replay: EnvironmentReplaySnapshot,
    pub recipes: &'a RecipePlan,
    pub source_extent: [u32; 2],
    pub max_chunk_bytes: u64,
    pub limits: &'a wgpu::Limits,
    pub quota: BoundedQuota,
    pub has_renderable_views: bool,
}
