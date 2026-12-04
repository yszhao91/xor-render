//! 多灯资源状态、执行与逐视口主图读取；计划和提交分别归属子模块。
use super::{
    SceneRenderer,
    light_clusters::{ClusterView, DepthParams, LightClusters},
    light_tables::LightTable,
};
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease, ResourceReservation},
    uploads::FrameUploads,
};
use crate::production::LocalLightingDiagnostics;
mod allocations;
mod commit;
mod directory;
mod frame_plan;
mod graph;
mod plan;
mod program_selection;
pub(in crate::canvas_wgpu) use frame_plan::{LightFramePlan, LightPlanningBase};
pub(super) struct LocalLightingState {
    pub table: LightTable,
    pub compute: Option<LightClusters>,
    pub directory_program: Option<std::sync::Arc<super::light_clusters::DirectoryProgram>>,
    pub views: Vec<ClusterView>,
    pub bindings: Vec<super::instance_binding::SceneBindGroup>,
    pub depths: Vec<Option<DepthParams>>,
    pub base_binding: Option<super::instance_binding::SceneBindGroup>,
    pub stats: LocalLightingDiagnostics,
    pub budget: ResourceBudget,
}
impl LocalLightingState {
    pub fn new(
        device: &wgpu::Device,
        enabled: bool,
        limit: u64,
        mut timing: Option<&mut CreationTiming>,
    ) -> Self {
        let (budget, seed) = ResourceBudget::with_initial(limit, 64);
        let mut state = Self {
            table: CreationTiming::factory(
                timing.as_deref_mut(),
                "local_lighting",
                "local_resources",
                "resource_factory",
                "light_table",
                || LightTable::new(device, seed),
            ),
            compute: enabled.then(|| match timing {
                Some(probe) if probe.enabled() => LightClusters::new_profiled(device, Some(probe)),
                _ => LightClusters::new(device),
            }),
            directory_program: None,
            views: Vec::new(),
            bindings: Vec::new(),
            depths: Vec::new(),
            base_binding: None,
            stats: Default::default(),
            budget,
        };
        state.update_budget_stats();
        state
    }

    /// 消费整帧已准入种子；同一账本保留旧读者，不再发生恢复中途预算拒绝。
    pub(in crate::canvas_wgpu) fn reset_resources_admitted(
        &mut self,
        device: &wgpu::Device,
        seed: ResourceLease,
    ) {
        let table = LightTable::new(device, seed);
        self.table = table;
        self.views.clear();
        self.bindings.clear();
        self.depths.clear();
        self.base_binding = None;
        self.stats = Default::default();
        self.update_budget_stats();
    }

    /// 只保留实际视口Compute/FS资源；≤4灯走Uniform、空视口没有灯表读者。
    pub(in crate::canvas_wgpu) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for view in &self.views {
            view.retain_resources(uploads);
        }
    }

    fn update_budget_stats(&mut self) {
        let current = self.views.iter().fold(self.table.capacity, |bytes, view| {
            bytes
                .checked_add(view.resident_bytes())
                .expect("当前容量经过整体准入")
        });
        let live = self.budget.used_bytes();
        self.stats.tracked_live_capacity_bytes = live;
        self.stats.tracked_current_capacity_bytes = current;
        // 已完成帧仍可由日志或后继依赖保留；未消费计划预留也归入差额。
        self.stats.tracked_retained_capacity_bytes = live.saturating_sub(current);
        self.stats.tracked_budget_bytes = self.budget.limit_bytes();
    }
}

fn reserve_lighting(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceReservation, CanvasRenderError> {
    budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "局部灯表/候选目录/参数的所有活版本逻辑容量",
            requested_bytes: bytes,
            reserved_bytes: required_bytes.saturating_sub(bytes),
            max_bytes: limit_bytes,
        },
        _ => CanvasRenderError::InvalidSceneLight {
            reason: "局部灯资源容量算术溢出",
        },
    })
}
impl SceneRenderer {
    pub(super) fn encode_local_lights(
        &self,
        encoder: &mut wgpu::CommandEncoder,
    ) -> crate::production::RenderWorkStats {
        let mut work = crate::production::RenderWorkStats::default();
        if let Some(compute) = &self.local_lighting.compute {
            for view in &self.local_lighting.views {
                compute.encode(encoder, view);
                work.compute_dispatches += 1;
            }
        }
        work.pipeline_bind_calls = work.compute_dispatches;
        work.resource_bind_calls = work.compute_dispatches;
        work
    }
    pub(super) fn light_binding(&self, slot: usize) -> &super::instance_binding::SceneBindGroup {
        self.local_lighting
            .bindings
            .get(slot)
            .unwrap_or(&self.uniform_bind_group)
    }
    pub(super) fn light_grid(&self, slot: usize) -> [u32; 4] {
        self.local_lighting.views.get(slot).map_or([0; 4], |v| {
            [
                v.plan.tiles_x,
                v.plan.tiles_y,
                v.plan.words,
                if v.plan.directory.is_some() { 2 } else { 1 },
            ]
        })
    }
}
