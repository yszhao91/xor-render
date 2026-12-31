//! 场景编辑视口独占的显示层。在宿主颜色完成之后绘制，不写 HDR、深度、对象 ID 或时域历史。
use super::{views::FrameView, WgpuCanvasRenderer, WgpuCanvasTarget};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot},
};
use rcmg_game::{Vec2, Vec3};
pub(super) mod compass;
mod icons;
mod ink;
pub(super) mod layout;
mod pipeline;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Guides {
    pub(super) mode: Option<CanvasGizmoMode>,
    grid: bool,
    pub(super) icons: bool,
    programs: Option<pipeline::Programs>,
}
impl Guides {
    pub(super) fn grid_active(&self) -> bool {
        self.mode.is_some() && self.grid
    }
}
impl WgpuCanvasRenderer {
    /// 在 Scene3D 启用像素手柄与可选参考层。None 恢复普通渲染，旧式网格手柄仍可显式开启。
    pub fn set_editor_guides(&mut self, mode: Option<CanvasGizmoMode>, grid: bool, icons: bool) {
        if mode.is_some() {
            self.set_gizmo_mode(CanvasGizmoMode::Hidden);
        }
        self.guides.mode = mode;
        self.guides.grid = grid;
        self.guides.icons = icons;
    }
    pub(super) fn encode_guides(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        views: &super::views::FrameViewsPlan,
    ) {
        let Some(mode) = self.guides.mode else { return };
        let Some((depth, multi)) = self.scene.guide_depth() else {
            return;
        };
        let scene = &self.scene_snapshot;
        for &view in views
            .views()
            .iter()
            .filter(|v| v.profile == RenderCanvasProfile::Scene3D)
        {
            let mut drawing = ink::Drawing::default();
            if self.guides.icons {
                drawing.icons(&view, scene);
            }
            let mask = crate::canvas_scene::CanvasLayerMask::from_bits(view.cull_mask);
            if mode != CanvasGizmoMode::Hidden {
                if let Some(obj) = scene
                    .objects
                    .iter()
                    .find(|o| o.selected && super::interaction::eligible(scene, o, Some(mask)))
                {
                    let h = view.rect.height as f32;
                    if let Some(g) =
                        layout::Layout::new(view.camera, obj, view.rect.width as f32 / h, h)
                    {
                        drawing.gizmo(g, mode);
                    }
                }
            }
            if self.guides.grid || !drawing.0.is_empty() {
                pipeline::Programs::prepare(&mut self.guides.programs, target, multi).draw(
                    target,
                    view,
                    depth,
                    self.guides.grid,
                    self.world_frame.origin(),
                    &drawing,
                );
            }
        }
    }
}
