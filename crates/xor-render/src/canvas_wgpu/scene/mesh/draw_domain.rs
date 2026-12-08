//! 绘制来源由生成入口明确标记；不借材质、层或GPU身份位猜测编辑工具。
use crate::canvas::RenderCanvasProfile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) enum SceneDrawDomain {
    #[default]
    Scene,
    EditorOverlay,
    /// 纯交互显示：不进入任何真实表面/阴影/可见间接命令。
    VisualFeedback,
    /// 常驻辅助物可在Game显示，但不属于表面ID/法线/运动等作者输出。
    DisplayHelper,
}

impl SceneDrawDomain {
    pub(in crate::canvas_wgpu::scene) fn visible_in(self, profile: RenderCanvasProfile) -> bool {
        self != Self::VisualFeedback
            && (matches!(self, Self::Scene | Self::DisplayHelper)
                || profile != RenderCanvasProfile::Game)
    }
}

impl From<crate::canvas_scene::CanvasInteractionRole> for SceneDrawDomain {
    fn from(role: crate::canvas_scene::CanvasInteractionRole) -> Self {
        match role {
            crate::canvas_scene::CanvasInteractionRole::VisualFeedback => Self::VisualFeedback,
            crate::canvas_scene::CanvasInteractionRole::DisplayHelper => Self::DisplayHelper,
            _ => Self::Scene,
        }
    }
}
