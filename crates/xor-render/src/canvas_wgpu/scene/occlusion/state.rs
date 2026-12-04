//! 默认off的观察producer；缓存资源版本与计划准入分离，没有query状态机。
use super::{
    catalog_gpu::SeedResources,
    pipeline::{OcclusionProgramStage, ProducerPipelines, ScenePipelineInputs},
    planning::{CatalogAction, FrameAction, OcclusionFramePlan, SeedInputCapacities, ViewAction},
    resources::PyramidResources,
};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct OcclusionViewDesc {
    pub(in crate::canvas_wgpu::scene) slot: u32,
    /// 同HDR的完整Canvas坐标，不能移动为私有texture的0-origin viewport。
    pub(in crate::canvas_wgpu::scene) rect: [u32; 4],
}

#[derive(Clone, Copy, Default)]
pub(in crate::canvas_wgpu::scene) struct OcclusionProducerStats {
    pub(in crate::canvas_wgpu::scene) recorded: bool,
    pub(in crate::canvas_wgpu::scene) enabled: bool,
    pub(in crate::canvas_wgpu::scene) unsupported_reason: Option<&'static str>,
    pub(in crate::canvas_wgpu::scene) view_count: u32,
    pub(in crate::canvas_wgpu::scene) seed_candidates: u32,
    pub(in crate::canvas_wgpu::scene) seed_bins: u32,
    pub(in crate::canvas_wgpu::scene) seed_index_work_bound: u64,
    pub(in crate::canvas_wgpu::scene) current_capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) live_capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) retained_capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) budget_bytes: u64,
}

pub(in crate::canvas_wgpu::scene) struct OcclusionProducer {
    pub(super) budget: ResourceBudget,
    pub(super) catalog: Option<SeedResources>,
    pub(super) views: Vec<PyramidResources>,
    pub(super) pipelines: Option<ProducerPipelines>,
    pub(super) frame_views: Vec<OcclusionViewDesc>,
    pub(super) capacities: Option<SeedInputCapacities>,
    pub(super) active: bool,
    last: OcclusionProducerStats,
}

impl OcclusionProducer {
    /// 仅浅克隆真实五Compute/四Depth句柄，证明失败或暖帧保留的是原程序。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_program_pipelines(
        &self,
    ) -> Option<([wgpu::ComputePipeline; 5], [wgpu::RenderPipeline; 4])> {
        self.pipelines.as_ref().map(|pipelines| {
            (
                [
                    pipelines.initialize.clone(),
                    pipelines.select.clone(),
                    pipelines.finalize.clone(),
                    pipelines.base.clone(),
                    pipelines.reduce.clone(),
                ],
                pipelines.depth.clone(),
            )
        })
    }

    pub(in crate::canvas_wgpu::scene) fn has_program(&self) -> bool {
        self.pipelines.is_some()
    }

    /// 仅错误Scope中的候选创建，不改变producer资源、活动状态或旧程序。
    pub(in crate::canvas_wgpu::scene) fn stage_new_program(
        &self,
        device: &wgpu::Device,
        scene: ScenePipelineInputs<'_>,
    ) -> Option<OcclusionProgramStage> {
        self.pipelines
            .is_none()
            .then(|| OcclusionProgramStage(ProducerPipelines::new(device, scene)))
    }

    /// 准备全部获准后发布；稳定帧没有候选，也不会重新创建任何PSO。
    pub(in crate::canvas_wgpu::scene) fn publish_program(
        &mut self,
        candidate: Option<OcclusionProgramStage>,
    ) {
        if let Some(candidate) = candidate {
            assert!(self.pipelines.is_none(), "M1候选只能安装到未准备的程序槽");
            self.pipelines = Some(candidate.0);
        }
    }

    pub(in crate::canvas_wgpu::scene) fn has_render_work(&self) -> bool {
        self.active
    }

    pub(in crate::canvas_wgpu::scene) fn has_seed_selection(&self) -> bool {
        self.active && self.catalog.is_some()
    }
    pub(in crate::canvas_wgpu::scene) fn new(budget: ResourceBudget) -> Self {
        Self {
            budget,
            catalog: None,
            views: Vec::new(),
            pipelines: None,
            frame_views: Vec::new(),
            capacities: None,
            active: false,
            last: Default::default(),
        }
    }

    /// 所有业务资源计划和共同uploads.prepare成功后调用；这里没有可失败预算/身份分配。
    /// native设备OOM仍属于wgpu错误，不把逻辑准入等同物理显存保证。
    pub(in crate::canvas_wgpu::scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        plan: OcclusionFramePlan,
        _scene: ScenePipelineInputs<'_>,
    ) {
        self.active = false;
        self.frame_views.clear();
        self.capacities = None;
        self.last = Default::default();
        let (catalog, views, capacities) = match plan.action {
            FrameAction::NoWork { reason, enabled } => {
                self.last.enabled = enabled;
                self.last.unsupported_reason = reason;
                self.refresh_memory();
                return;
            }
            FrameAction::Render {
                catalog,
                views,
                capacities,
            } => (catalog, views, capacities),
        };
        let pipelines = self
            .pipelines
            .as_ref()
            .expect("M1实际Render提交前已预热程序");
        match catalog {
            CatalogAction::Reuse => {}
            CatalogAction::Empty => self.catalog = None,
            CatalogAction::Replace(plan, leases) => {
                self.catalog = Some(SeedResources::new(
                    device,
                    *plan,
                    leases,
                    &pipelines.draw_layout,
                ))
            }
        }
        let mut old: Vec<_> = std::mem::take(&mut self.views)
            .into_iter()
            .map(Some)
            .collect();
        for (desc, action) in views {
            let resource = match action {
                ViewAction::Reuse(index) => {
                    old[index].take().expect("计划保证每旧slot最多复用一次")
                }
                ViewAction::New(layout, recipes, leases) => {
                    PyramidResources::new(device, desc.slot, layout, recipes, leases, pipelines)
                }
            };
            self.frame_views.push(desc);
            self.views.push(resource);
        }
        drop(old);
        self.capacities = Some(capacities);
        self.active = true;
        self.last.enabled = true;
        self.last.view_count = self.views.len() as u32;
        if let Some(catalog) = &self.catalog {
            self.last.seed_candidates = catalog.plan.candidates.len() as u32;
            self.last.seed_bins = catalog.plan.bins.len() as u32;
            self.last.seed_index_work_bound =
                catalog.plan.selected_indices * self.views.len() as u64;
        }
        self.refresh_memory();
    }

    pub(in crate::canvas_wgpu::scene) fn stats(&self) -> OcclusionProducerStats {
        let mut stats = self.last;
        stats.live_capacity_bytes = self.budget.used_bytes();
        stats.retained_capacity_bytes = stats
            .live_capacity_bytes
            .saturating_sub(stats.current_capacity_bytes);
        stats
    }

    pub(super) fn mark_recorded(&mut self) {
        self.last.recorded = true;
    }

    fn refresh_memory(&mut self) {
        self.last.current_capacity_bytes = self
            .views
            .iter()
            .map(PyramidResources::logical_bytes)
            .sum::<u64>()
            + self
                .catalog
                .as_ref()
                .map_or(0, |c| c.leases.iter().map(|l| l.bytes()).sum());
        self.last.live_capacity_bytes = self.budget.used_bytes();
        self.last.retained_capacity_bytes = self
            .last
            .live_capacity_bytes
            .saturating_sub(self.last.current_capacity_bytes);
        self.last.budget_bytes = self.budget.limit_bytes();
    }
}
