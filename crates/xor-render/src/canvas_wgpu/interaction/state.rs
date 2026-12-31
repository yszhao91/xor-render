//! 交互状态数据；算法归属各事务模块。
use super::*;
#[derive(Debug, Clone)]
pub(super) struct ActiveGizmo {
    pub(super) object_id: String,
    pub(super) mode: CanvasGizmoMode,
    pub(super) axis: CanvasGizmoAxis,
    pub(super) basis: crate::canvas_scene::CanvasGizmoBasis,
    pub(super) start: [f32; 2],
    pub(super) last_amount: f32,
    pub(super) coupling: CanvasGizmoCoupling,
    pub(super) space: Option<CanvasGizmoSpace>,
    pub(super) scalar: Option<crate::canvas_wgpu::guides::components::Handle>,
}

#[derive(Debug, Clone)]
pub(super) struct ActiveSelection {
    pub(super) start: [f32; 2],
    pub(super) current: [f32; 2],
    pub(super) additive: bool,
    pub(super) dragged: bool,
    pub(super) pressed_object_id: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct ActiveObjectDrag {
    pub(super) object_id: String,
    pub(super) start_pointer: [f32; 2],
    pub(super) current_pointer: [f32; 2],
    pub(super) start_world: [f32; 3],
    pub(super) current_world: [f32; 3],
    pub(super) dragged: bool,
}

#[derive(Debug, Default)]
pub(in crate::canvas_wgpu) struct SceneInteractionController {
    pub(in crate::canvas_wgpu) guide_height: Option<f32>,
    pub(in crate::canvas_wgpu) guide_compass: bool,
    pub(in crate::canvas_wgpu) guide_space: Option<CanvasGizmoSpace>,
    pub(in crate::canvas_wgpu) guide_selection:
        Option<std::sync::Arc<crate::canvas_scene::CanvasEditorGuideSelection>>,
    pub(in crate::canvas_wgpu) guide_camera_cut: bool,
    pub(super) compass_pressed: Option<crate::canvas_scene::CanvasStandardView>,
    /// 拖动期间固定起点比例，防止预览写回改变透视深度导致递归漂移。
    pub(super) guide_layout: Option<crate::canvas_wgpu::guides::layout::Layout>,
    pub(super) active_gizmo: Option<ActiveGizmo>,
    pub(super) active_selection: Option<ActiveSelection>,
    pub(super) active_object_drag: Option<ActiveObjectDrag>,
    pub(super) suppress_next_click: bool,
}
