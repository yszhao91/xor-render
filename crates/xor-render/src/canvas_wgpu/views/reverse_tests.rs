//! 真实解析/裁剪/Orbit/CSM的Reverse-Z合同；期望来自独立f64相似三角形。
use super::{FrameViewsPlan, ViewCamera};
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::camera::OrbitCamera,
};
use rcmg_core::Mat4;
use rcmg_game::Vec4;

fn source(orthographic: bool) -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [3.0, 2.0, 7.0],
        target: Some([1.0, -1.0, 0.0]),
        up: Some([0.0, 1.0, 0.0]),
        rotation_degrees: [0.0; 3],
        cull_mask: CanvasLayerMask::ALL,
        projection: if orthographic {
            CanvasProjection::Orthographic {
                vertical_size: 6.0,
                near: 0.1,
                far: 100.0,
            }
        } else {
            CanvasProjection::Perspective {
                vertical_fov_degrees: 50.0,
                near: 0.1,
                far: 100.0,
            }
        },
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}
fn scale(value: [f64; 3], scalar: f64) -> [f64; 3] {
    value.map(|v| v * scalar)
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(value: [f64; 3]) -> [f64; 3] {
    let length = value.into_iter().map(|v| v * v).sum::<f64>().sqrt();
    scale(value, length.recip())
}

fn analytic_point(source: CanvasSceneCamera, normalized: [f64; 2], depth: f64) -> [f64; 3] {
    let eye = source.position.map(f64::from);
    let target = source.target.unwrap().map(f64::from);
    let forward = unit(std::array::from_fn(|axis| target[axis] - eye[axis]));
    let right = unit(cross(forward, source.up.unwrap().map(f64::from)));
    let up = cross(right, forward);
    let half_height = match source.projection {
        CanvasProjection::Perspective {
            vertical_fov_degrees,
            ..
        } => (f64::from(vertical_fov_degrees).to_radians() * 0.5).tan() * depth,
        CanvasProjection::Orthographic { vertical_size, .. } => f64::from(vertical_size) * 0.5,
    };
    let horizontal = (normalized[0] * 2.0 - 1.0) * (80.0 / 60.0) * half_height;
    let vertical = (1.0 - normalized[1] * 2.0) * half_height;
    add(
        add(eye, scale(forward, depth)),
        add(scale(right, horizontal), scale(up, vertical)),
    )
}

fn assert_point(actual: [f64; 3], expected: [f64; 3], depth: f64) {
    // f32 pose、P/VP逆和射线的误差按眼位及深度尺度计；不使用固定绝对far阈值。
    let bound = 64.0 * f64::from(f32::EPSILON) * (7.0 + depth + 1.0);
    for (axis, (value, golden)) in actual.into_iter().zip(expected).enumerate() {
        assert!(
            (value - golden).abs() <= bound,
            "axis={axis}: {actual:?} vs {expected:?}; bound={bound}"
        );
    }
}

fn homogeneous(matrix: Mat4, normalized: [f32; 2], depth: f32) -> [f64; 3] {
    let value = matrix
        * Vec4::new(
            normalized[0] * 2.0 - 1.0,
            1.0 - normalized[1] * 2.0,
            depth,
            1.0,
        );
    let point = value.truncate() / value.w;
    [point.x, point.y, point.z].map(f64::from)
}

mod geometry;
mod navigation;
