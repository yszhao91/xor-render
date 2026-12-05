//! Transform Gizmo 的辅助网格装配。

use rcmg_core::Mat4;
use rcmg_game::Vec3;

use crate::canvas_scene::{CanvasGizmoAxis, CanvasGizmoMode, CanvasSceneShape};

use super::super::interaction::GIZMO_LENGTH;
use super::mesh::{append_mesh, PrimitiveMeshes, SceneVertex};

pub(super) fn append_gizmo(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    origin: Vec3,
    mode: CanvasGizmoMode,
    primitives: &PrimitiveMeshes,
) {
    if mode == CanvasGizmoMode::Rotate {
        for axis in [CanvasGizmoAxis::X, CanvasGizmoAxis::Y, CanvasGizmoAxis::Z] {
            append_rotation_ring(vertices, indices, origin, axis, primitives);
        }
        return;
    }
    for axis in [CanvasGizmoAxis::X, CanvasGizmoAxis::Y, CanvasGizmoAxis::Z] {
        let direction = vec3(axis.direction());
        let bar_scale = match axis {
            CanvasGizmoAxis::X => [GIZMO_LENGTH, 0.055, 0.055],
            CanvasGizmoAxis::Y => [0.055, GIZMO_LENGTH, 0.055],
            CanvasGizmoAxis::Z => [0.055, 0.055, GIZMO_LENGTH],
        };
        append_mesh(
            vertices,
            indices,
            primitives.get(CanvasSceneShape::Cube),
            Mat4::from_translation(origin + direction * (GIZMO_LENGTH * 0.5))
                * Mat4::from_scale(vec3(bar_scale)),
            axis_color(axis),
        );
        let handle = if mode == CanvasGizmoMode::Scale {
            0.22
        } else {
            0.16
        };
        append_mesh(
            vertices,
            indices,
            primitives.get(CanvasSceneShape::Cube),
            Mat4::from_translation(origin + direction * GIZMO_LENGTH)
                * Mat4::from_scale(Vec3::splat(handle)),
            axis_color(axis),
        );
    }
}

fn append_rotation_ring(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    origin: Vec3,
    axis: CanvasGizmoAxis,
    primitives: &PrimitiveMeshes,
) {
    const SEGMENTS: usize = 32;
    for index in 0..SEGMENTS {
        let angle = std::f32::consts::TAU * index as f32 / SEGMENTS as f32;
        let point = match axis {
            CanvasGizmoAxis::X => Vec3::new(0.0, angle.cos(), angle.sin()),
            CanvasGizmoAxis::Y => Vec3::new(angle.cos(), 0.0, angle.sin()),
            CanvasGizmoAxis::Z => Vec3::new(angle.cos(), angle.sin(), 0.0),
        };
        append_mesh(
            vertices,
            indices,
            primitives.get(CanvasSceneShape::Cube),
            Mat4::from_translation(origin + point * GIZMO_LENGTH)
                * Mat4::from_scale(Vec3::splat(0.075)),
            axis_color(axis),
        );
    }
}

fn axis_color(axis: CanvasGizmoAxis) -> [f32; 4] {
    match axis {
        CanvasGizmoAxis::X => [0.96, 0.20, 0.24, 1.0],
        CanvasGizmoAxis::Y => [0.20, 0.86, 0.38, 1.0],
        CanvasGizmoAxis::Z => [0.20, 0.48, 1.0, 1.0],
    }
}

fn vec3(value: [f32; 3]) -> Vec3 {
    Vec3::new(value[0], value[1], value[2])
}
