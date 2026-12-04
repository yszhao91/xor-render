//! Post目录最后加入原完整图；资源身份来自同次已准入allocation/lease。
use super::plan::AuthorPostPlan;
use crate::canvas_wgpu::{
    scene::{targets::AttachmentRole, SceneFrameGraphPlan, SceneRenderer},
    views::FrameViewsPlan,
    CanvasRenderError,
};
use crate::production::{
    ScenePostGraphLayout, TemporalColorGraphFormat, TemporalColorGraphTexture, TemporalGraphBuffer,
    TemporalGraphBufferUsage,
};
use std::sync::Arc;
impl AuthorPostPlan {
    fn graph_layout(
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
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_author_post_graph(
        &self,
        graph: SceneFrameGraphPlan,
        post: &AuthorPostPlan,
        views: &FrameViewsPlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &graph {
            SceneFrameGraphPlan::NoRender => return Ok(graph),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        if !post.enabled() && !current.scene_post_layout().enabled() {
            return Ok(graph);
        }
        let layout = post.graph_layout(views)?;
        debug_assert_eq!(post.enabled(), layout.enabled());
        if current.scene_post_layout() == &layout
            && current
                .passes()
                .contains(&crate::production::ProductionPass::AuthorScenePost)
                == layout.enabled()
        {
            return Ok(graph);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_scene_post_resources(config, layout)
            .map(|g| SceneFrameGraphPlan::Replace(Box::new(g)))
            .map_err(|e| CanvasRenderError::ProgramPreparationFailed {
                stage: "ScenePost完整联合图",
                reason: e.to_string(),
            })
    }
}
