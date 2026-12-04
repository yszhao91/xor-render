//! 覆盖层与三维交互共享的工作平面投影接口。
use super::*;
impl crate::canvas_wgpu::WgpuCanvasRenderer {
    /// 将归一化视口坐标投影到当前交互工作平面。
    ///
    /// 二维覆盖层与三维场景对象由此共享同一坐标契约，宿主无需复制相机数学。
    pub fn project_interaction_workplane(
        &self,
        pointer: [f32; 2],
        aspect_ratio: f32,
    ) -> Option<[f32; 3]> {
        match self.interaction_mode {
            CanvasInteractionMode::Workplane { origin, normal }
            | CanvasInteractionMode::SelectOnWorkplane { origin, normal } => {
                project_workplane(self.camera, pointer, aspect_ratio, origin, normal)
            }
            CanvasInteractionMode::Navigate => None,
        }
    }
}
