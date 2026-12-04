//! 环境CPU状态入口；首次实际绘制前不创建任何GPU资源。
use super::{
    binding_cache::CookBindingReuse,
    cache::{CookScratch, DfgResource, FallbackBank, HdrCurrent},
    capabilities::EnvironmentCapabilities,
    dispatch::DiffuseDispatch,
    pipeline::CookPipelines,
    sheen::SheenState,
    streaming::{BoundedStream, ScheduledRange},
};
use crate::{
    canvas_scene::EnvironmentMode,
    canvas_wgpu::resource_budget::ResourceBudget,
    production::{EnvironmentDiagnostics, EnvironmentUpdatePolicy},
};
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct EnvironmentState {
    pub(super) capabilities: EnvironmentCapabilities,
    pub(in crate::canvas_wgpu::scene) budget: ResourceBudget,
    pub(super) max_evaluations: u64,
    pub(super) diffuse_dispatch: DiffuseDispatch,
    pub(super) binding_reuse: CookBindingReuse,
    #[cfg(test)]
    pub(super) binding_force_locked: bool,
    #[cfg(test)]
    pub(super) diffuse_force_locked: bool,
    pub(super) bank: Option<FallbackBank>,
    pub(super) dfg: Option<Arc<DfgResource>>,
    pub(super) hdr: Option<HdrCurrent>,
    pub(super) hdr_asset: Option<crate::production::RenderEnvironmentAsset>,
    pub(super) pipelines: Option<Arc<CookPipelines>>,
    pub(super) scheduled_cook: Option<Arc<CookScratch>>,
    pub(super) scheduled_range: Option<ScheduledRange>,
    pub(super) update_policy: EnvironmentUpdatePolicy,
    pub(super) stream: BoundedStream,
    pub(super) sheen: SheenState,
    pub(super) probes: super::probes::ProbeState,
    pub(super) mode: EnvironmentMode,
    pub(super) version_id: u64,
    pub(super) next_version: u64,
    pub(super) authoritative_rebuild_required: bool,
    pub(super) last: EnvironmentDiagnostics,
}

impl EnvironmentState {
    /// 查询原环境账本；不提取source名、不克隆owner、不触发Cook或poll。
    pub(in crate::canvas_wgpu::scene) fn budget_usage(&self) -> (u64, u64) {
        (self.budget.used_bytes(), self.budget.limit_bytes())
    }
    /// 当前已接受帧的实际新Copy字节，不构造源字符串和完整容量诊断。
    pub(in crate::canvas_wgpu) fn frame_copy_bytes(&self) -> (u64, u64) {
        (
            self.last.source_uploaded_bytes,
            self.last.params_uploaded_bytes,
        )
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn new(
        capabilities: EnvironmentCapabilities,
        budget: ResourceBudget,
        max_evaluations: u64,
    ) -> Self {
        Self::new_with_policy(
            capabilities,
            budget,
            max_evaluations,
            EnvironmentUpdatePolicy::Immediate,
        )
    }

    /// 策略在真实Device构造时固定；旧入口仍保持Immediate，不跨journal切策略。
    pub(in crate::canvas_wgpu) fn new_with_policy(
        capabilities: EnvironmentCapabilities,
        budget: ResourceBudget,
        max_evaluations: u64,
        update_policy: EnvironmentUpdatePolicy,
    ) -> Self {
        let diffuse_dispatch = DiffuseDispatch::production_default(&capabilities);
        Self {
            capabilities,
            budget,
            max_evaluations,
            diffuse_dispatch,
            binding_reuse: CookBindingReuse::from_reuse(false),
            #[cfg(test)]
            binding_force_locked: false,
            #[cfg(test)]
            diffuse_force_locked: false,
            bank: None,
            dfg: None,
            hdr: None,
            hdr_asset: None,
            pipelines: None,
            scheduled_cook: None,
            scheduled_range: None,
            update_policy,
            stream: BoundedStream::default(),
            sheen: SheenState::default(),
            probes: Default::default(),
            mode: EnvironmentMode::Preview,
            version_id: 0,
            next_version: 1,
            authoritative_rebuild_required: false,
            last: EnvironmentDiagnostics::default(),
        }
    }

    pub(in crate::canvas_wgpu) fn mode(&self) -> EnvironmentMode {
        self.mode
    }
    /// 只报告本次实际主图可采样原HDR Cube的事实，Preview/黑fallback不能冒充天空历史。
    pub(in crate::canvas_wgpu) fn temporal_sky_history_ready(&self) -> bool {
        self.capabilities.sampling_supported
            && self.mode == EnvironmentMode::HdrIbl
            && self.hdr.is_some()
    }
    pub(in crate::canvas_wgpu) fn authoritative_rebuild_required(&self) -> bool {
        self.authoritative_rebuild_required
    }
    pub(in crate::canvas_wgpu) fn cook_required(&self) -> bool {
        self.scheduled_cook.is_some()
    }
    pub(in crate::canvas_wgpu) fn dfg_cook_required(&self) -> bool {
        if let (Some(range), Some(scratch)) = (&self.scheduled_range, &self.scheduled_cook) {
            return scratch.bound_recipes[range.start..range.end]
                .iter()
                .any(|bound| bound.recipe.kind == super::recipes::RecipeKind::Dfg);
        }
        self.scheduled_cook
            .as_ref()
            .is_some_and(|scratch| scratch.plan.dfg_required)
    }
}
