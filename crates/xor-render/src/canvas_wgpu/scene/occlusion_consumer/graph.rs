//! 相同未来producer/query票据参与最后联合编译，未创建GPU前完成全部检查。
use super::super::{SceneFrameGraphPlan, SceneOcclusionPlan, SceneRenderer};
use crate::canvas_wgpu::CanvasRenderError;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_occlusion_query_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        occlusion: &SceneOcclusionPlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let graph = match plan {
            SceneFrameGraphPlan::NoRender => return Ok(SceneFrameGraphPlan::NoRender),
            SceneFrameGraphPlan::Reuse
                if self.graph.occlusion_query_layout() == &occlusion.consumer.graph =>
            {
                return Ok(SceneFrameGraphPlan::Reuse);
            }
            SceneFrameGraphPlan::Reuse => Box::new(self.graph.clone()),
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || graph.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        (*graph)
            .with_occlusion_queries(config, occlusion.consumer.graph.clone())
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
                stage: "M2同帧HZB实际读者联合图",
                reason: e.to_string(),
            })
    }
}
