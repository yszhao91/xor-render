//! 未来粒子票据最后扩展原完整图，取消未commit时预留自动退款。
use super::{SceneFrameGraphPlan, SceneRenderer};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_particle_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        particles: &super::super::particles::ParticleFramePlan,
    ) -> Result<SceneFrameGraphPlan, crate::canvas_wgpu::CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let layout = particles.graph_layout();
        if current.particle_layout().as_ref() == layout.as_ref() {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_particle_resources(config, layout)
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|_| {
                super::super::particles::invalid("", "粒子真实资源/主HDR/Surface联合图拒绝")
            })
    }
}
