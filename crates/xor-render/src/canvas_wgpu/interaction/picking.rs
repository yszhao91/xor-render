//! RCMG 射线拾取与屏幕空间 Gizmo 数学。

mod box_selection;
#[cfg(test)]
mod tests;

pub(super) use box_selection::pick_objects_in_rect;

use xor_math::{Ray, Vec3, Vec4};

use crate::canvas_scene::{
    CanvasGizmoAxis, CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};

use super::InteractionCamera;
use super::{ActiveGizmo, GIZMO_LENGTH, GIZMO_PICK_RADIUS};
#[cfg(test)]
use crate::canvas_wgpu::camera::OrbitCamera;
use crate::canvas_wgpu::object_transform;

/// 控制点采用稳定的屏幕空间命中半径，避免缩放后无法选择。
const CONTROL_POINT_PICK_RADIUS: f32 = 0.018;
/// 曲线容差以视口高度为基准；投影后比较使模型空间容差随相机缩放自动变化。
const CURVE_PICK_RADIUS: f32 = 0.012;

mod gizmo;
mod objects;
mod ray;
mod semantic;
mod surface_sample;
mod triangle_ray;
pub(super) use gizmo::{drag_amount, pick_gizmo};
use objects::*;
pub(super) use objects::{
    pick_front_surface, pick_object, pick_object_with_geometry, picked_world_position,
};
pub(in crate::canvas_wgpu) use ray::project_workplane;
use ray::*;
pub(in crate::canvas_wgpu) use semantic::semantic_target_position;

#[cfg(test)]
mod native_tests;

#[cfg(test)]
mod surface_hit_tests;
#[cfg(test)]
pub(in crate::canvas_wgpu::interaction) mod work;

#[cfg(test)]
mod surface_sample_tests;
