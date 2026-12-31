//! Post目录最后加入原完整图；资源身份来自同次已准入allocation/lease。
use super::plan::AuthorPostPlan;
use crate::canvas_wgpu::{
    scene::targets::AttachmentRole, views::FrameViewsPlan, CanvasRenderError,
};
use crate::production::{
    ScenePostGraphLayout, TemporalColorGraphFormat, TemporalColorGraphTexture, TemporalGraphBuffer,
    TemporalGraphBufferUsage,
};
use std::sync::Arc;
impl AuthorPostPlan {
    pub(in crate::canvas_wgpu::scene) fn graph_layout(
        &self,
        views: &FrameViewsPlan,
    ) -> Result<Arc<ScenePostGraphLayout>, CanvasRenderError> {
        let Self::Render { output, .. } = self else {
            return Ok(Arc::default());
        };
        let allocation = output
            .get(AttachmentRole::ScenePostHdr)
            .expect("单Post输出已联合准入");
        let key = allocation.key();
        let lease = allocation.lease();
        let mask = views
            .views()
            .iter()
            .filter(|v| {
                matches!(
                    v.profile,
                    crate::canvas::RenderCanvasProfile::Scene3D
                        | crate::canvas::RenderCanvasProfile::Game
                )
            })
            .fold(0u32, |mask, v| mask | (1u32 << v.output_slot));
        ScenePostGraphLayout::new(
            mask,
            TemporalColorGraphTexture {
                allocation_id: lease.id(),
                logical_bytes: lease.bytes(),
                extent: [key.extent[0], key.extent[1]],
                format: TemporalColorGraphFormat::Rgba16Float,
            },
            self.uniform_lease().map(|u| TemporalGraphBuffer {
                allocation_id: u.id(),
                logical_bytes: u.bytes(),
                usage: TemporalGraphBufferUsage::Uniform,
            }),
        )
        .map(Arc::new)
        .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
            stage: "ScenePost资源图",
            reason: e.to_string(),
        })
    }
}
