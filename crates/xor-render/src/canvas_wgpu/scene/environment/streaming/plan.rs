//! 已准入分帧事务；显示、候选安装、Compute与部分Copy的完整合同一次固定。
use super::super::{plan::NewHdrPlan, tickets::BankTickets, types::EnvironmentSourceIdentity};
use super::{
    access::BatchAccessPlan,
    parameters::ParameterPlan,
    types::{BatchPlan, CandidateProgressSnapshot},
    upload_plan::HdrRowsPlan,
};
use crate::{
    canvas_scene::EnvironmentMode, canvas_wgpu::uploads::EnvironmentReplaySnapshot,
    production::EnvironmentDeferReason,
};

pub(in crate::canvas_wgpu::scene::environment) enum CandidateAction {
    Keep,
    Install(Box<NewHdrPlan>),
    Retire,
    Promote,
}

pub(in crate::canvas_wgpu::scene::environment) struct BoundedFramePlan {
    pub has_views: bool,
    pub rebuild: bool,
    pub action: CandidateAction,
    pub parameters: ParameterPlan,
    pub bank: Option<BankTickets>,
    pub mode: EnvironmentMode,
    pub batch: Option<BatchPlan>,
    pub progress: Option<CandidateProgressSnapshot>,
    pub candidate_complete: bool,
    pub desired: Option<EnvironmentSourceIdentity>,
    pub defer_reason: Option<EnvironmentDeferReason>,
    pub minimum_required: u64,
    pub replay: EnvironmentReplaySnapshot,
    pub batch_id: u64,
    pub max_chunk_bytes: u64,
    pub rows: Option<HdrRowsPlan>,
    pub access: Option<BatchAccessPlan>,
    pub retry_candidate_parameters: bool,
    pub request_descriptor: Option<std::sync::Arc<super::request::RequestDescriptor>>,
}
