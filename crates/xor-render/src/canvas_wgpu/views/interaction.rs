//! 交互功能与网格高亮表现分开；关闭线框提示不能禁用选择或Gizmo。
use super::{FrameView, FrameViewsPlan};

impl FrameView {
    pub(in crate::canvas_wgpu) fn highlight_interactions(self) -> bool {
        self.editor_interaction() && self.interaction_highlights
    }
}

impl FrameViewsPlan {
    /// 同一已准入view同时供绘制需求、实际Shader与响应附件使用。
    pub(in crate::canvas_wgpu) fn with_editor_display(mut self, enabled: bool, grid: bool) -> Self {
        self.guide_depth = grid
            && self
                .views
                .iter()
                .any(|v| v.profile == crate::canvas::RenderCanvasProfile::Scene3D);
        for view in &mut self.views {
            view.interaction_highlights = enabled;
        }
        self
    }
}
