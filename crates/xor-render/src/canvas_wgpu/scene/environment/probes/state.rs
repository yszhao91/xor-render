//! 局部源仅保存真实active/candidate owner；没有第二环境manager或每源额度。
use super::super::{
    cache::{CookScratch, HdrVersion},
    streaming::{state::Candidate, types::BatchRange},
};
use super::ProbeParameters;
use crate::{
    canvas_scene::CanvasSceneReflectionProbe,
    canvas_wgpu::{resource_budget::ResourceLease, uploads::ReplayableCopyReceipt},
    production::RenderEnvironmentAsset,
};
use std::sync::Arc;

#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::environment) struct ActiveProbe {
    pub author: CanvasSceneReflectionProbe,
    pub version: Arc<HdrVersion>,
    pub asset: RenderEnvironmentAsset,
}
pub(in crate::canvas_wgpu::scene::environment) struct ProbeCandidate {
    pub slot: usize,
    pub work: Candidate,
}
pub(in crate::canvas_wgpu::scene::environment) struct ProbeScheduled {
    pub scratch: Arc<CookScratch>,
    pub version: Arc<HdrVersion>,
    pub range: BatchRange,
    pub token: super::super::streaming::completion::CookBatchToken,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene::environment) struct ProbeState {
    pub active: [Option<ActiveProbe>; 2],
    pub candidate: Option<ProbeCandidate>,
    pub scheduled: Option<ProbeScheduled>,
    pub packet: Option<ProbeParameters>,
    pub packet_receipt: Option<ReplayableCopyReceipt>,
    pub next_slot: usize,
    pub graph_owners: Vec<ResourceLease>,
    pub diagnostics: crate::production::ReflectionProbeDiagnostics,
}
