//! 正常/恢复共用未来材质声明；稳定帧O(1)，数值Delta只核k条实际写。
use super::super::{EnvironmentFramePlan, EnvironmentState};
use super::{SheenEnvironmentPlan, graph_frame::graph_layout};
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceLease,
        scene::{SceneRenderer, SceneUpdatePlan, resources::SceneResourcePlan},
        views::FrameViewsPlan,
    },
    production::SheenGraphLayout,
};
use std::sync::Arc;

pub(in crate::canvas_wgpu) struct SceneSheenPlan {
    pub(super) environment: SheenEnvironmentPlan,
    pub(super) graph: Arc<SheenGraphLayout>,
    pub(super) owners: Vec<ResourceLease>,
    pub(super) draw_count: usize,
    pub(super) render: bool,
}
impl SceneSheenPlan {
    /// joint quota只读取已固定的真实E/Charlie批次数值。
    pub(in crate::canvas_wgpu) fn evaluation_count(&self) -> u64 {
        self.environment.evaluation_count()
    }
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        self.environment.cook_required()
    }
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene) fn sheen_scene_draw_count(&self) -> usize {
        self.sheen.scene_draw_count
    }
    fn scene_plan(
        &self,
        environment: &EnvironmentFramePlan,
        count: usize,
        views: &FrameViewsPlan,
    ) -> Result<SceneSheenPlan, CanvasRenderError> {
        let render = views.has_renderable_views();
        if count > 0 && render && !self.capabilities.sampling_supported {
            return Err(CanvasRenderError::UnsupportedGpuEnvironment {
                reason: "Sheen要求真实FullBindings能量采样，LegacyModes未提供此能力",
            });
        }
        let plan = self.plan_sheen_environment(environment, count > 0, render)?;
        debug_assert!(plan.new_capacity_bytes() <= self.budget.used_bytes());
        let (graph, owners) = graph_layout(self, environment, &plan, count > 0 && render)?;
        Ok(SceneSheenPlan {
            environment: plan,
            graph,
            owners,
            draw_count: count,
            render,
        })
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_sheen(
        &self,
        future: &SceneUpdatePlan,
        environment: &EnvironmentFramePlan,
        views: &FrameViewsPlan,
    ) -> Result<SceneSheenPlan, CanvasRenderError> {
        self.environment
            .scene_plan(environment, future.sheen_draw_count(self), views)
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_sheen(
        &self,
        future: &SceneResourcePlan,
        environment: &EnvironmentFramePlan,
        views: &FrameViewsPlan,
    ) -> Result<SceneSheenPlan, CanvasRenderError> {
        self.environment
            .scene_plan(environment, super::demand::count_mesh(future.mesh()), views)
    }
    pub(in crate::canvas_wgpu) fn commit_scene_sheen(
        &mut self,
        device: &wgpu::Device,
        plan: SceneSheenPlan,
    ) {
        self.environment.sheen.scene_draw_count = plan.draw_count;
        self.environment.sheen.frame_recipes = plan.environment.recipe_count();
        self.environment.sheen.frame_evaluations = plan.environment.evaluation_count();
        // NoRender旧图保持实际收费；不能丢仍由旧图/绑定读取的原票据。
        if plan.render {
            self.environment.sheen.graph_owners = plan.owners;
        }
        self.environment
            .commit_sheen_environment(device, plan.environment);
    }
}
