//! 运行时owner和完成事实；asset两Arc一直保留到候选完成或安全退役。
use super::super::{
    cache::{HdrCurrent, HdrVersion},
    types::EnvironmentSourceIdentity,
};
use super::{
    completion::CookBatchToken,
    types::{BatchRange, CandidateProgressSnapshot},
};
use crate::{
    canvas_wgpu::uploads::{EnvironmentReplaySnapshot, ReplayableCopyReceipt},
    production::{EnvironmentDeferReason, RenderEnvironmentAsset},
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

pub(in crate::canvas_wgpu::scene::environment) struct Candidate {
    pub current: HdrCurrent,
    pub asset: RenderEnvironmentAsset,
    pub parameter_receipt: ReplayableCopyReceipt,
    pub source_rows_completed: u32,
    pub recipe_prefix_completed: usize,
    pub batch: Option<PendingBatch>,
    pub total_recipes: usize,
}

pub(in crate::canvas_wgpu::scene::environment) enum PendingBatch {
    Source {
        range: BatchRange,
        receipt: ReplayableCopyReceipt,
    },
    Cook {
        range: BatchRange,
        token: CookBatchToken,
    },
}

impl Candidate {
    /// 一次原子事实快照允许纯计划看到刚完成的batch，commit不临时重新选range。
    pub(in crate::canvas_wgpu::scene::environment) fn progress(&self) -> CandidateProgressSnapshot {
        let mut progress = CandidateProgressSnapshot {
            source_rows_completed: self.source_rows_completed,
            recipe_prefix_completed: self.recipe_prefix_completed,
            batch_pending: false,
        };
        match &self.batch {
            Some(PendingBatch::Source {
                range:
                    BatchRange::SourceRows {
                        origin_y,
                        row_count,
                    },
                receipt,
            }) => {
                if receipt.is_completed() {
                    progress.source_rows_completed = origin_y + row_count;
                } else {
                    progress.batch_pending = !receipt.is_cancelled_or_idle();
                }
            }
            Some(PendingBatch::Cook {
                range: BatchRange::Recipes { end, .. },
                token,
            }) => {
                if token.is_completed() {
                    progress.recipe_prefix_completed = *end;
                } else {
                    progress.batch_pending = token.is_pending();
                }
            }
            Some(_) => unreachable!("Source/Cook回执只匹配自身类型range"),
            None => {}
        }
        progress
    }

    pub(in crate::canvas_wgpu::scene::environment) fn complete(
        &self,
        progress: CandidateProgressSnapshot,
        parameters_completed: bool,
    ) -> bool {
        super::completion::candidate_is_complete(
            progress,
            self.current.version.layout.source_extent[1],
            self.total_recipes,
            parameters_completed,
        )
    }
}

pub(in crate::canvas_wgpu::scene::environment) struct ScheduledRange {
    pub version: Arc<HdrVersion>,
    pub start: usize,
    pub end: usize,
    pub token: CookBatchToken,
    pub device_epoch: u64,
    pub batch_id: u64,
    pub repeated: bool,
}

pub(in crate::canvas_wgpu::scene::environment) struct BoundedStream {
    pub candidate: Option<Candidate>,
    pub active_parameter_receipt: Option<ReplayableCopyReceipt>,
    pub desired: Option<EnvironmentSourceIdentity>,
    pub device_epoch: u64,
    pub next_batch: u64,
    pub last_batch: u64,
    pub defer_reason: Option<EnvironmentDeferReason>,
    pub minimum_required: u64,
    pub replay: EnvironmentReplaySnapshot,
    pub graph: Option<(super::access::BatchAccessPlan, BatchRange, u64)>,
    pub repeated_cooks: AtomicU64,
    pub request_cache: Option<Arc<super::request::RequestDescriptor>>,
}

impl Default for BoundedStream {
    fn default() -> Self {
        // 构造器保持不可失败；epoch耗尽用0标记，纯计划在任何GPU创建前拒绝。
        let epoch = NEXT_EPOCH
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .unwrap_or(0);
        Self {
            candidate: None,
            active_parameter_receipt: None,
            desired: None,
            device_epoch: epoch,
            next_batch: 1,
            last_batch: 0,
            defer_reason: None,
            minimum_required: 0,
            replay: EnvironmentReplaySnapshot::default(),
            graph: None,
            repeated_cooks: AtomicU64::new(0),
            request_cache: None,
        }
    }
}
