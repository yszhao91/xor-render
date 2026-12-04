//! 原MaterialGpuCache的窄转接；不另建纹理manager或作者目录。
use super::MaterialGpuCache;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::ResourceBudget,
    scene::textures::{
        TextureStreamingPlan, TextureStreamingStats, streaming::planning::StreamingFrame,
    },
    uploads::FrameUploads,
};
impl MaterialGpuCache {
    pub(in crate::canvas_wgpu::scene) fn streaming_pending(&self) -> bool {
        self.textures.streaming_pending()
    }
    pub(in crate::canvas_wgpu::scene) fn streaming_promotion_ready(&self) -> bool {
        self.textures.streaming_promotion_ready()
    }
    pub(in crate::canvas_wgpu::scene) fn streaming_stats(&self) -> TextureStreamingStats {
        self.textures.streaming_stats()
    }
    pub(in crate::canvas_wgpu::scene) fn plan_streaming(
        &self,
        frame: StreamingFrame<'_>,
        budget: &ResourceBudget,
    ) -> Result<TextureStreamingPlan, CanvasRenderError> {
        self.textures.plan_streaming(frame, budget)
    }
    pub(in crate::canvas_wgpu::scene) fn commit_streaming(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: TextureStreamingPlan,
    ) {
        self.textures
            .commit_streaming(device, encoder, uploads, plan);
    }
}
