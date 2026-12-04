//! 正常/恢复借同次未来mesh；候选复制不会发布作者材质或失效几何目录。
use super::{SceneRenderer, SceneResourcePlan, SceneUpdatePlan};
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{
        CanvasRenderError,
        scene::{
            mesh::SceneMesh,
            textures::{
                TextureStreamingPlan, TextureStreamingStats, streaming::planning::StreamingFrame,
            },
        },
        uploads::FrameUploads,
        views::FrameViewsPlan,
    },
    production::MaterialTextureResidencyPolicy,
};
/// 原帧桥已扣除同域真实replay和其它上传预留的共同剩余额度。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct TextureStreamingFrameBudget {
    pub(in crate::canvas_wgpu) max_chunk_bytes: u64,
    pub(in crate::canvas_wgpu) available_padded_bytes: u64,
    pub(in crate::canvas_wgpu) available_staging_bytes: u64,
    pub(in crate::canvas_wgpu) replayed_bytes: u64,
    /// 本帧安装新作者源目录时禁止沿旧捕获来源发Copy；下一有效帧再开始。
    pub(in crate::canvas_wgpu) source_changed: bool,
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn texture_streaming_pending(&self) -> bool {
        self.config.material_texture_residency == MaterialTextureResidencyPolicy::Auto
            && self
                .materials
                .as_ref()
                .is_some_and(|m| m.streaming_pending())
    }
    pub(in crate::canvas_wgpu) fn texture_streaming_promotion_ready(&self) -> bool {
        self.config.material_texture_residency == MaterialTextureResidencyPolicy::Auto
            && self
                .materials
                .as_ref()
                .is_some_and(|m| m.streaming_promotion_ready())
    }
    pub(in crate::canvas_wgpu) fn texture_streaming_stats(&self) -> TextureStreamingStats {
        self.materials
            .as_ref()
            .map_or_else(Default::default, |m| m.streaming_stats())
    }
    pub(in crate::canvas_wgpu) fn plan_texture_streaming(
        &self,
        scene_plan: &SceneUpdatePlan,
        snapshot: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        budget: TextureStreamingFrameBudget,
    ) -> Result<TextureStreamingPlan, CanvasRenderError> {
        self.plan_texture_streaming_mesh(
            scene_plan.mesh(self),
            scene_plan.catalog_changed(),
            snapshot,
            views,
            budget,
        )
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_texture_streaming(
        &self,
        scene_plan: &SceneResourcePlan,
        snapshot: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        budget: TextureStreamingFrameBudget,
    ) -> Result<TextureStreamingPlan, CanvasRenderError> {
        self.plan_texture_streaming_mesh(scene_plan.mesh(), true, snapshot, views, budget)
    }
    fn plan_texture_streaming_mesh(
        &self,
        mesh: &SceneMesh,
        rebuild_geometry: bool,
        snapshot: &CanvasSceneSnapshot,
        views: &FrameViewsPlan,
        budget: TextureStreamingFrameBudget,
    ) -> Result<TextureStreamingPlan, CanvasRenderError> {
        if self.config.material_texture_residency != MaterialTextureResidencyPolicy::Auto
            || budget.source_changed
            || !views.has_renderable_views()
        {
            return Ok(TextureStreamingPlan::empty());
        }
        let Some(materials) = &self.materials else {
            return Ok(TextureStreamingPlan::empty());
        };
        materials.plan_streaming(
            StreamingFrame {
                mesh,
                snapshot,
                views,
                rebuild_geometry,
                settings: self.config.material_texture_streaming,
                max_chunk: budget.max_chunk_bytes,
                available_staging_bytes: budget.available_staging_bytes,
                available_padded_bytes: budget.available_padded_bytes.min(
                    self.config
                        .material_texture_streaming
                        .max_upload_bytes_per_frame
                        .saturating_sub(budget.replayed_bytes),
                ),
                replayed_bytes: budget.replayed_bytes,
            },
            &self.resident_texture_budget,
        )
    }
    /// 共同upload.prepare/Graph/Scope成功且Scene已提交后消费；不产生临时Queue写。
    pub(in crate::canvas_wgpu) fn commit_texture_streaming(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: TextureStreamingPlan,
    ) {
        if let Some(materials) = &mut self.materials {
            materials.commit_streaming(device, encoder, uploads, plan);
        }
    }
}
