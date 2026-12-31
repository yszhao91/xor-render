//! 环境/Sheen完成纯计划后消费其真实剩余额度；所有票据先于任何GPU创建。
use super::super::{
    plan::{EnvironmentFramePlan, NewHdrPlan},
    streaming::{
        access::BatchAccessPlan,
        types::{BatchPlan, CandidateProgressSnapshot},
        upload_plan::HdrRowsPlan,
    },
};
use super::{parameters::ProbeParameters, state::ActiveProbe};
use crate::{
    canvas_scene::CanvasSceneReflectionProbe,
    canvas_wgpu::{resource_budget::ResourceLease, uploads::EnvironmentReplaySnapshot},
    production::RenderEnvironmentAsset,
};

pub(in crate::canvas_wgpu) struct EnvironmentProbeInputs<'a> {
    pub probes: &'a [CanvasSceneReflectionProbe],
    pub assets: &'a [RenderEnvironmentAsset],
    pub environment: &'a EnvironmentFramePlan,
    pub other_evaluations: u64,
    pub replay: EnvironmentReplaySnapshot,
    pub max_chunk_bytes: u64,
    pub has_views: bool,
    pub rebuild: bool,
}
pub(in crate::canvas_wgpu) struct EnvironmentProbePlan {
    pub staging_bytes: u64,
    pub new_capacity_bytes: u64,
    pub evaluation_count: u64,
    pub source_copy_bytes: u64,
    pub active_changed: bool,
    pub(super) diagnostics: crate::production::ReflectionProbeDiagnostics,
    pub(super) render: bool,
    pub(super) active: [Option<ActiveProbe>; 2],
    pub(super) action: CandidateAction,
    pub(super) progress: Option<CandidateProgressSnapshot>,
    pub(super) batch: Option<BatchPlan>,
    pub(super) rows: Option<HdrRowsPlan>,
    pub(super) access: Option<BatchAccessPlan>,
    pub(super) parameters: Option<ProbeParameters>,
    pub(super) shrink_parameters: bool,
    pub(super) base_parameters: crate::production::EnvironmentParameters,
    pub(super) packet_lease: Option<ResourceLease>,
    pub(super) retry_candidate_parameters: bool,
}
pub(super) enum CandidateAction {
    Keep,
    Retire,
    Install { slot: usize, plan: Box<NewHdrPlan> },
    Promote,
}
impl EnvironmentProbePlan {
    /// 是否存在真实probe消费者；未Ready也使用同版黑Cube而非冒充Ready。
    pub(in crate::canvas_wgpu) fn enabled(&self) -> bool {
        self.parameters.is_some()
    }
    /// 本次探针包写时复制会替换全局采样前缀的实际绑定。
    pub(in crate::canvas_wgpu) fn packet_allocation_id(&self) -> Option<u64> {
        self.packet_lease.as_ref().map(ResourceLease::id)
    }

    pub(in crate::canvas_wgpu) fn needs_cook_program(&self) -> bool {
        matches!(self.action, CandidateAction::Install { .. }) || self.evaluation_count != 0
    }
}
