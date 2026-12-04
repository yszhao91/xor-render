//! 所有旧base图重建结束后扩展Lightmap真实Copy/采样；NoRender不发布新来源。
use super::SceneRecoveryPlan;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceLease,
    scene::{SceneFrameGraphPlan, SceneRenderer},
    uploads::LightmapReplayWrite,
};
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn extend_lightmap_graph(
        &mut self,
        renderer: &SceneRenderer,
        replay: &[LightmapReplayWrite],
    ) -> Result<Vec<ResourceLease>, CanvasRenderError> {
        let graph = std::mem::replace(&mut self.graph, SceneFrameGraphPlan::NoRender);
        let (graph, owners) =
            renderer.plan_lightmap_frame_graph(graph, self.lightmap.gpu.as_ref(), replay)?;
        self.graph = graph;
        Ok(owners)
    }
}
