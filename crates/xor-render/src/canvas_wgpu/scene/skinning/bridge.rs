//! 未来scene目录和原预算仅通过窄借用进入同批skin计划。
use super::{budget, plan::SkinningFramePlan};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        SceneMesh, SceneRenderer,
        resources::{SceneResourcePlan, SceneUpdatePlan},
    },
    views::FrameViewsPlan,
};
impl SceneRenderer {
    fn plan_skinning(
        &self,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        views: &FrameViewsPlan,
        recovery: bool,
    ) -> Result<SkinningFramePlan, CanvasRenderError> {
        let motion = views.auxiliary_outputs().motion_vectors;
        if views.has_renderable_views() && !mesh.skinning.actors.is_empty() {
            budget::validate(
                &device.limits(),
                motion,
                self.pipelines.storage_instances,
                views.auxiliary_outputs().object_id,
            )?;
        }
        let mut plan = self.skinning.plan(
            &device.limits(),
            mesh.skinning.clone(),
            &mesh.geometry_pages,
            self.geometry_pages.budget(),
            self.instance_buffers.resource_budget(),
            views.has_renderable_views(),
            recovery,
        )?;
        plan.admit_previous(&device.limits(), self.geometry_pages.budget(), motion)?;
        Ok(plan)
    }
    pub(in crate::canvas_wgpu) fn plan_scene_skinning(
        &self,
        device: &wgpu::Device,
        future: &SceneUpdatePlan,
        views: &FrameViewsPlan,
    ) -> Result<SkinningFramePlan, CanvasRenderError> {
        self.plan_skinning(device, future.mesh(self), views, false)
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_skinning(
        &self,
        device: &wgpu::Device,
        future: &SceneResourcePlan,
        views: &FrameViewsPlan,
    ) -> Result<SkinningFramePlan, CanvasRenderError> {
        self.plan_skinning(device, future.mesh(), views, true)
    }
}
