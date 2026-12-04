//! 局部影借未来同版Scene和原账本；帧入口不接触私有mesh或另建灯源。
use super::{
    SceneFrameGraphPlan, SceneMesh, SceneRenderer,
    local_shadows::{LocalShadowFrameInputs, LocalShadowFramePlan, LocalShadowLightingSnapshot},
    resources::{SceneResourcePlan, SceneUpdatePlan},
};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
};

impl SceneRenderer {
    /// 分域的图票据从同次计划取得；外层不访问Scene私有owner。
    pub(in crate::canvas_wgpu) fn plan_local_shadow_graph_owners(
        &self,
        plan: &LocalShadowFramePlan,
    ) -> (
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ) {
        plan.resource_leases(&self.local_shadows)
    }
    pub(in crate::canvas_wgpu) fn commit_local_shadow_graph_owners(
        &mut self,
        owners: (
            Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
            Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
        ),
    ) {
        self.local_shadow_graph_owners = owners;
    }
    /// 与本次获准灯表相同的来源顺序；四灯Uniform上限不隐式截断。
    fn plan_local_shadow_mesh(
        &self,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        source: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        lighting_changed: bool,
        catalog_changed: bool,
    ) -> Result<LocalShadowFramePlan, CanvasRenderError> {
        self.local_shadows.plan(
            &device.limits(),
            &self.target_budget,
            &self.visibility_budget,
            LocalShadowFrameInputs {
                source,
                views,
                mesh,
                lighting_changed,
                catalog_changed,
                gpu_casters: self.config.gpu_visibility && self.shadow_casters_enabled,
                index_mode: self.indirect_index_mode,
                local_light_limit: if self.local_lighting.compute.is_some() {
                    4096
                } else {
                    4
                },
            },
        )
    }

    pub(in crate::canvas_wgpu) fn plan_scene_local_shadows(
        &self,
        device: &wgpu::Device,
        future: &SceneUpdatePlan,
        source: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        lighting_changed: bool,
    ) -> Result<LocalShadowFramePlan, CanvasRenderError> {
        self.plan_local_shadow_mesh(
            device,
            future.mesh(self),
            source,
            views,
            lighting_changed,
            future.catalog_changed(),
        )
    }

    pub(in crate::canvas_wgpu::scene) fn plan_recovery_local_shadows(
        &self,
        device: &wgpu::Device,
        future: &SceneResourcePlan,
        source: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
    ) -> Result<LocalShadowFramePlan, CanvasRenderError> {
        self.plan_local_shadow_mesh(device, future.mesh(), source, views, true, true)
    }

    pub(in crate::canvas_wgpu) fn plan_local_shadow_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        shadows: &LocalShadowFramePlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        let layout = shadows.graph_layout();
        if current.local_shadow_layout().as_ref() == layout.as_ref() {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_local_shadow_resources(config, layout)
            .map(|graph| SceneFrameGraphPlan::Replace(Box::new(graph)))
            .map_err(|_| CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "局部影与同版几何、材质和主图依赖无法获准",
            })
    }

    pub(in crate::canvas_wgpu) fn commit_scene_local_shadows(
        &mut self,
        device: &wgpu::Device,
        plan: LocalShadowFramePlan,
    ) {
        self.local_shadows.commit(device, plan);
    }

    pub(in crate::canvas_wgpu::scene) fn local_shadow_lighting_snapshot(
        &self,
    ) -> Option<LocalShadowLightingSnapshot> {
        self.local_shadows.lighting_snapshot()
    }
}
