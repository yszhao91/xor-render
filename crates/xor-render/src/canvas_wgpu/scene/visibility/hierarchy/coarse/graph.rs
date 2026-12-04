//! 源/本帧packed范围只借真实原visibility lease，图缓存不成为第二资源权威。
use super::SpatialFramePlan;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{SceneFrameGraphPlan, SceneRenderer},
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_spatial_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        spatial: &SpatialFramePlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let graph = match plan {
            SceneFrameGraphPlan::NoRender => return Ok(SceneFrameGraphPlan::NoRender),
            SceneFrameGraphPlan::Reuse
                if self.graph.spatial_coarse_layout() == spatial.graph_layout() =>
            {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            SceneFrameGraphPlan::Reuse => Box::new(self.graph.clone()),
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some();
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        (*graph)
            .with_spatial_coarse(config, spatial.graph_layout().clone())
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
                stage: "有界HISM同版root copy联合图",
                reason: e.to_string(),
            })
    }
}
