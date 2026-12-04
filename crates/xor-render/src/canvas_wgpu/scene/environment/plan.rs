//! 无生命周期整帧计划固定Ready观察、资源owner、完整准入和参数。
use super::{
    cache::{CookScratch, DfgResource, HdrVersion},
    layout::EnvironmentLayout,
    recipes::RecipePlan,
    tickets::{BankTickets, HdrTickets},
};
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    production::{EnvironmentParameters, RenderEnvironmentAsset},
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum EnvironmentPlanningBase {
    Current,
    AuthoritativeRebuild,
}

pub(in crate::canvas_wgpu) struct EnvironmentPlanInputs<'a> {
    pub assets: &'a [RenderEnvironmentAsset],
    pub input: &'a CanvasSceneEnvironment,
    pub has_renderable_views: bool,
    pub max_chunk_bytes: u64,
    pub base: EnvironmentPlanningBase,
    pub environment_replay: crate::canvas_wgpu::uploads::EnvironmentReplaySnapshot,
}

pub(in crate::canvas_wgpu) struct EnvironmentFramePlan {
    pub staging_bytes: u64,
    pub new_capacity_bytes: u64,
    pub evaluation_count: u64,
    pub recipe_count: u32,
    pub cook_required: bool,
    pub(super) action: PlanAction,
}

pub(super) enum PlanAction {
    /// 完整active/标量/完成事实已匹配，稳定帧无需再分配有界候选计划。
    BoundedIdle {
        replay: crate::canvas_wgpu::uploads::EnvironmentReplaySnapshot,
    },
    Bounded(Box<super::streaming::BoundedFramePlan>),
    NoRender {
        rebuild_requested: bool,
    },
    Legacy {
        mode: EnvironmentMode,
    },
    Fallback {
        bank: Option<BankTickets>,
        replacement_params: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
        parameters: EnvironmentParameters,
        copy_parameters: bool,
        version_id: u64,
        mode: EnvironmentMode,
    },
    ReuseHdr {
        version: Arc<HdrVersion>,
        scratch: Option<Arc<CookScratch>>,
        parameters: EnvironmentParameters,
        copy_parameters: bool,
    },
    ReplaceHdr(Box<NewHdrPlan>),
}

pub(super) struct NewHdrPlan {
    pub asset: RenderEnvironmentAsset,
    pub layout: EnvironmentLayout,
    pub recipes: RecipePlan,
    pub tickets: HdrTickets,
    pub existing_dfg: Option<Arc<DfgResource>>,
    pub parameters: EnvironmentParameters,
    pub initial_bank_parameters: EnvironmentParameters,
    pub version_id: u64,
}

impl EnvironmentFramePlan {
    pub(super) fn simple(action: PlanAction, staging_bytes: u64, new_capacity_bytes: u64) -> Self {
        Self {
            action,
            staging_bytes,
            new_capacity_bytes,
            evaluation_count: 0,
            recipe_count: 0,
            cook_required: false,
        }
    }
}
