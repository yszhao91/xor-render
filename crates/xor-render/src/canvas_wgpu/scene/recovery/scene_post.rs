use super::{
    super::{post::author::AuthorPostPlan, SceneFrameGraphPlan, SceneRenderer},
    SceneRecoveryPlan,
};
use crate::canvas_wgpu::{views::FrameViewsPlan, CanvasRenderError};
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn extend_author_post_graph(
        &mut self,
        renderer: &SceneRenderer,
        post: &AuthorPostPlan,
        views: &FrameViewsPlan,
    ) -> Result<(), CanvasRenderError> {
        let old = std::mem::replace(&mut self.graph, SceneFrameGraphPlan::NoRender);
        self.graph = renderer.plan_author_post_graph(old, post, views)?;
        Ok(())
    }
}
