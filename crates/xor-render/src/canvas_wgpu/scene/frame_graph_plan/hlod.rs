//! 本帧cut真实票据最后扩图；NoRender不换图，不丢旧读者的预算凭证。
use super::{SceneFrameGraphPlan, SceneRenderer};
use crate::canvas_wgpu::{CanvasRenderError, scene::HlodFramePlan};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_hlod_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        hlod: &HlodFramePlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        if current.hlod_layout().as_ref() == hlod.graph_layout().as_ref() {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_hlod_cut_resources(config, hlod.graph_layout().clone())
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|_| CanvasRenderError::InvalidEnvironment {
                reason: "HLOD实际cut不能与本帧联合图配对",
            })
    }
}
