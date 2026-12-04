//! 内部深度需求只补入有效3D view，不篡改作者requested_auxiliary_outputs。
use super::FrameViewsPlan;
use crate::canvas::RenderCanvasProfile;
impl FrameViewsPlan {
    pub(in crate::canvas_wgpu) fn with_scene_post_depth(mut self, enabled: bool) -> Self {
        if enabled {
            for view in &mut self.views {
                if matches!(
                    view.profile,
                    RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game
                ) {
                    view.auxiliary_outputs.depth = true;
                }
            }
        }
        self
    }
    pub(in crate::canvas_wgpu) fn has_scene_post_views(&self) -> bool {
        self.views.iter().any(|v| {
            matches!(
                v.profile,
                RenderCanvasProfile::Scene3D | RenderCanvasProfile::Game
            )
        })
    }
}
