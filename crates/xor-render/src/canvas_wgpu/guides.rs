//! 场景编辑视口独占的显示层。在宿主颜色完成之后绘制，不写 HDR、深度、对象 ID 或时域历史。
use super::{WgpuCanvasRenderer, WgpuCanvasTarget, views::FrameView};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot},
};
use rcmg_game::{Vec2, Vec3};
pub(super) mod compass;
pub(super) mod components;
mod icons;
pub(super) mod ink;
pub(super) mod layout;
mod pipeline;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Guides {
    pub(super) mode: Option<CanvasGizmoMode>,
    grid: bool,
    pub(super) icons: bool,
    pub(super) space: Option<crate::canvas_scene::CanvasGizmoSpace>,
    pub(super) selection: Option<std::sync::Arc<crate::canvas_scene::CanvasEditorGuideSelection>>,
    programs: Option<pipeline::Programs>,
    observed_handles: Vec<crate::canvas_scene::CanvasGuideHandleObservation>,
    observed_selection: Option<String>,
    observed_geometry: [usize; 4],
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
    /// 安装编辑器选中引用及坐标系。宿主持有来源，旧调用可以继续使用默认工具合同。
    pub fn set_editor_guide_selection(
        &mut self,
        space: crate::canvas_scene::CanvasGizmoSpace,
        selection: Option<std::sync::Arc<crate::canvas_scene::CanvasEditorGuideSelection>>,
    ) {
        self.guides.space = Some(space);
        self.guides.selection = selection;
    }

    /// 只读最近编辑帧的控制点，用于编辑器自动化、检查及辅助技术。
    pub fn editor_guide_handles(
        &self,
    ) -> (
        Option<&str>,
        &[crate::canvas_scene::CanvasGuideHandleObservation],
    ) {
        (
            self.guides.observed_selection.as_deref(),
            &self.guides.observed_handles,
        )
    }

    /// 碰撞体、附件、骨段、关节点最近一次在编辑帧的提交数量。
    pub fn editor_guide_geometry(&self) -> [usize; 4] {
        self.guides.observed_geometry
    }

    pub(super) fn encode_guides(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
        views: &super::views::FrameViewsPlan,
    ) {
        self.guides.observed_handles.clear();
        self.guides.observed_selection = None;
        self.guides.observed_geometry = [0; 4];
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
                if let Some(selection) = &self.guides.selection {
                    let handles = components::draw(
                        &mut drawing,
                        view.camera,
                        [view.rect.width as f32, view.rect.height as f32],
                        scene,
                        selection,
                    );
                    if self.guides.observed_selection.is_none() {
                        self.guides.observed_selection = Some(selection.entity_id.clone());
                        self.guides.observed_handles = handles;
                        self.guides.observed_geometry[0] = selection.colliders.len();
                        self.guides.observed_geometry[1] =
                            usize::from(selection.attachment.is_some());
                    }
                }
                if let Some(object) = scene
                    .objects
                    .iter()
                    .find(|o| o.selected && o.visible && o.layers.bits() & view.cull_mask != 0)
                {
                    let [bones, joints] =
                        self.scene.draw_skeleton_guides(object, &view, &mut drawing);
                    self.guides.observed_geometry[2] = bones;
                    self.guides.observed_geometry[3] = joints;
                }
            }
            if let Some(space) = self.guides.space {
                if mode != CanvasGizmoMode::Hidden
                    && view.rect.width >= 150
                    && view.rect.height >= 100
                {
                    let p = Vec2::new(22., view.rect.height as f32 - 24.);
                    drawing.circle(p, 11., 1.5, [0.68, 0.85, 1., 0.83]);
                    let path: &[[f32; 2]] = if mode == CanvasGizmoMode::Scale
                        || space == crate::canvas_scene::CanvasGizmoSpace::Local
                    {
                        &[[-3., -4.], [-3., 4.], [4., 4.]]
                    } else {
                        &[[-6., -4.], [-3., 4.], [0., -2.], [3., 4.], [6., -4.]]
                    };
                    drawing.path(p, path, [0.88, 0.95, 1., 1.]);
                }
            }
            let mask = crate::canvas_scene::CanvasLayerMask::from_bits(view.cull_mask);
            if mode != CanvasGizmoMode::Hidden {
                if let Some(obj) = scene.objects.iter().find(|o| {
                    o.selected
                        && super::interaction::eligible(scene, o, Some(mask))
                        && self
                            .guides
                            .selection
                            .as_ref()
                            .is_none_or(|s| s.allows_transform(&o.id))
                }) {
                    let h = view.rect.height as f32;
                    if let Some(g) = layout::Layout::for_space(
                        view.camera,
                        obj,
                        view.rect.width as f32 / h,
                        h,
                        self.guides.space,
                        mode,
                    ) {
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
