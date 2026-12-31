//! Canvas 场景拾取与 Transform Gizmo 指针解释。

use crate::canvas::{CanvasPointerButton, CanvasPointerInput, CanvasPointerPhase};
use crate::canvas_scene::{
    CanvasGizmoAxis, CanvasGizmoCoupling, CanvasGizmoInteraction, CanvasGizmoMode,
    CanvasGizmoPhase, CanvasGizmoSpace, CanvasInputOutcome, CanvasInteractionMode,
    CanvasObjectDragInteraction, CanvasObjectDragPhase, CanvasSceneSnapshot, CanvasSelectionRay,
};

use self::picking::{
    drag_amount, pick_front_surface, pick_gizmo, pick_object, pick_object_with_geometry,
    pick_objects_in_rect, picked_world_position,
};
pub(super) use self::picking::{project_workplane, semantic_target_position};
use super::camera::OrbitCamera;

mod picking;
mod pointer_query;
pub(super) use pointer_query::{
    front_surface_target, front_surface_target_with_reference, front_surface_target_with_sample,
    pointer_target, pointer_target_with_pixel_context,
};

#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod tests;

pub(super) const GIZMO_LENGTH: f32 = 1.6;
const GIZMO_PICK_RADIUS: f32 = 0.026;
const POINTER_DRAG_THRESHOLD: f32 = 0.004;

mod active_validation;
mod camera_math;
mod cancel;
mod compass;
mod component_guides;
pub(super) use camera_math::{InteractionCamera, NavigableCamera};
mod eligibility;
mod gizmo;
mod input;
mod pointer_geometry;
pub(super) use pointer_geometry::PointerGeometry;
mod math;
mod object_drag;
mod projection;
mod selection;
mod state;
pub(super) use eligibility::eligible;
pub(super) use eligibility::{target_eligible, target_geometry_eligible};
use math::{distance, subtract};
pub(super) use state::SceneInteractionController;
use state::{ActiveGizmo, ActiveObjectDrag, ActiveSelection};
