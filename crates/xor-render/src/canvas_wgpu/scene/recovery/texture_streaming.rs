//! 原恢复图最后合并候选新片及真实journal重放，不改变权威重建来源。
use super::SceneRecoveryPlan;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceLease,
    scene::{SceneFrameGraphPlan, SceneRenderer, TextureStreamingPlan},
    uploads::MaterialTextureReplayWrite,
};
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn extend_texture_streaming_graph(
        &mut self,
        renderer: &SceneRenderer,
        streaming: &TextureStreamingPlan,
        replay: &[MaterialTextureReplayWrite],
    ) -> Result<Vec<ResourceLease>, CanvasRenderError> {
        let previous = std::mem::replace(&mut self.graph, SceneFrameGraphPlan::NoRender);
        let (graph, owners) =
            renderer.plan_texture_streaming_frame_graph(previous, streaming, replay)?;
        self.graph = renderer.plan_occlusion_query_frame_graph(graph, &self.occlusion)?;
        Ok(owners)
    }
}
