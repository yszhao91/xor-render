//! 绘制来源由生成入口明确标记；不借材质、层或GPU身份位猜测编辑工具。
use crate::canvas::RenderCanvasProfile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) enum SceneDrawDomain {
    #[default]
    Scene,
    EditorOverlay,
    /// 纯交互显示：不进入任何真实表面/阴影/可见间接命令。
    VisualFeedback,
}

impl SceneDrawDomain {
    pub(in crate::canvas_wgpu::scene) fn visible_in(self, profile: RenderCanvasProfile) -> bool {
        self != Self::VisualFeedback
            && (self == Self::Scene || profile != RenderCanvasProfile::Game)
    }
}

impl From<crate::canvas_scene::CanvasInteractionRole> for SceneDrawDomain {
    fn from(role: crate::canvas_scene::CanvasInteractionRole) -> Self {
        if role == crate::canvas_scene::CanvasInteractionRole::VisualFeedback {
            Self::VisualFeedback
        } else {
            Self::Scene
        }
    }
}
