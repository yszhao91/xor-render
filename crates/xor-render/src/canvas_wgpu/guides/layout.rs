//! 只在编辑工具内将作者轴投影到物理像素，绘制、命中和角度计算共用。
use super::*;
use crate::canvas_scene::{
    CanvasGizmoAxis as Axis, CanvasGizmoCoupling as Coupling, CanvasSceneObject,
};
use crate::canvas_wgpu::interaction::InteractionCamera;
pub(super) const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];
pub(super) const SEGMENTS: usize = 112;
#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu) struct Layout {
    pub(super) pivot: Vec2,
    pub(super) axes: [Vec2; 3],
    pub(super) depth: [f32; 3],
    pub(super) radius: f32,
    metres: f32,
    extent: Vec2,
}
impl Layout {
    pub(in crate::canvas_wgpu) fn for_space(
        camera: impl InteractionCamera,
        object: &CanvasSceneObject,
        aspect: f32,
        height: f32,
        space: Option<crate::canvas_scene::CanvasGizmoSpace>,
        mode: CanvasGizmoMode,
    ) -> Option<Self> {
        let mut basis = object.gizmo_basis;
        if let Some(space) = space {
            if space == crate::canvas_scene::CanvasGizmoSpace::Local
                || mode == CanvasGizmoMode::Scale
            {
                let q = crate::canvas_scene::canvas_gizmo_rotation(object.rotation_degrees);
                basis.rotation_xyzw = [q.x, q.y, q.z, q.w];
            }
        }
        Self::projected(camera, object.position, basis, aspect, height)
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn new(
        camera: impl InteractionCamera,
        object: &CanvasSceneObject,
        aspect: f32,
        height: f32,
    ) -> Option<Self> {
        Self::projected(camera, object.position, object.gizmo_basis, aspect, height)
    }
    fn projected(
        camera: impl InteractionCamera,
        position: [f32; 3],
        basis: crate::canvas_scene::CanvasGizmoBasis,
        aspect: f32,
        height: f32,
    ) -> Option<Self> {
        let origin = Vec3::new(position[0], position[1], position[2]);
        let extent = Vec2::new(aspect * height, height);
        let pivot = pixels(camera.project(origin, aspect)?, extent);
        // 用同一深度上横纵两条弦取相机基底，兼容严格正交及透视视图。
        let normal = camera.ray([0.5, 0.5], aspect).direction;
        let plane = |uv| {
            let r = camera.ray(uv, aspect);
            r.origin + r.direction * ((origin - r.origin).dot(normal) / r.direction.dot(normal))
        };
        let dx = plane([1., 0.5]) - plane([0., 0.5]);
        let dy = plane([0.5, 1.]) - plane([0.5, 0.]);
        let radius = (height * 0.21).clamp(32., 100.);
        let metres = dy.length_squared().sqrt() * radius / height;
        if !metres.is_finite() || metres <= 0. || !dx.length_squared().sqrt().is_finite() {
            return None;
        }
        let dirs = AXES.map(|axis| {
            let [x, y, z] = basis.axis_direction(axis);
            Vec3::new(x, y, z)
        });
        let axes = dirs.map(|d| {
            Vec2::new(d.dot(dx.normalize_or_zero()), d.dot(dy.normalize_or_zero())) * radius
        });
        Some(Self {
            pivot,
            axes,
            depth: dirs.map(|d| -normal.dot(d)),
            radius,
            metres,
            extent,
        })
    }
    pub(super) fn ring(&self, i: usize, j: usize) -> (Vec2, f32) {
        let (sn, cs) = (std::f32::consts::TAU * j as f32 / SEGMENTS as f32).sin_cos();
        let (a, b) = ((i + 1) % 3, (i + 2) % 3);
        (
            self.pivot + self.axes[a] * cs + self.axes[b] * sn,
            self.depth[a] * cs + self.depth[b] * sn,
        )
    }
    pub(super) fn plane(&self, normal: usize) -> Option<[Vec2; 4]> {
        let (i, j) = plane_indices(normal);
        let (u, v) = (self.axes[i], self.axes[j]);
        if determinant(u, v).abs() < 0.24 * self.radius * self.radius {
            return None;
        }
        Some(
            [(0.2, 0.2), (0.4, 0.2), (0.4, 0.4), (0.2, 0.4)]
                .map(|(a, b)| self.pivot + u * a + v * b),
        )
    }

    pub(in crate::canvas_wgpu) fn handle(
        &self,
        mode: CanvasGizmoMode,
        uv: [f32; 2],
    ) -> Option<(Axis, Coupling)> {
        let p = pixels(uv, self.extent);
        if mode == CanvasGizmoMode::Scale && (p - self.pivot).length_squared() <= 64. {
            return Some((Axis::X, Coupling::UniformScale));
        }
        if mode == CanvasGizmoMode::Move {
            // 多片重叠时，与绘制一致，优先选择朝向相机的一片。
            for normal in self.plane_order().into_iter().rev() {
                let Some(corners) = self.plane(normal) else {
                    continue;
                };
                let (i, j) = plane_indices(normal);
                let [a, b] = plane_coordinates(
                    corners[0],
                    corners[1] - corners[0],
                    corners[3] - corners[0],
                    p,
                );
                if (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) {
                    return Some((
                        AXES[i],
                        Coupling::Plane {
                            axis: AXES[j],
                            amount: 0.,
                        },
                    ));
                }
            }
        }
        self.hit_axis(mode, p).map(|axis| (axis, Coupling::Single))
    }

    pub(super) fn plane_order(&self) -> [usize; 3] {
        let score = |n| {
            let (i, j) = plane_indices(n);
            self.depth[i] + self.depth[j]
        };
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| score(a).total_cmp(&score(b)));
        order
    }

    pub(in crate::canvas_wgpu) fn coupled_amount(
        &self,
        object: &CanvasSceneObject,
        axis: Axis,
        mode: CanvasGizmoMode,
        coupling: Coupling,
        drag: [[f32; 2]; 2],
        last: f32,
    ) -> Option<(f32, Coupling)> {
        let [start, end] = drag.map(|uv| pixels(uv, self.extent));
        match coupling {
            Coupling::Single => self
                .amount(object, axis, mode, drag[0], drag[1], last)
                .map(|amount| (amount, coupling)),
            Coupling::Property(_) => None,
            Coupling::UniformScale => {
                let d = end - start;
                let amount = (d.x - d.y) * std::f32::consts::FRAC_1_SQRT_2 / self.radius;
                amount.is_finite().then_some((amount, coupling))
            }
            Coupling::Plane { axis: other, .. } => {
                let [a, b] = plane_coordinates(
                    start,
                    self.axes[axis_index(axis)],
                    self.axes[axis_index(other)],
                    end,
                );
                let a = object.gizmo_basis.author_distance(a * self.metres)?;
                let b = object.gizmo_basis.author_distance(b * self.metres)?;
                Some((
                    a,
                    Coupling::Plane {
                        axis: other,
                        amount: b,
                    },
                ))
            }
        }
    }

    fn hit_axis(&self, mode: CanvasGizmoMode, p: Vec2) -> Option<Axis> {
        let mut best = 8.0;
        let mut hit = None;
        for (i, axis) in AXES.iter().enumerate() {
            let mut test = |a: Vec2, b: Vec2, z: f32| {
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0., 1.);
                let dist = (p - a - d * t).length_squared().sqrt() - 0.3 * z;
                if dist < best {
                    best = dist;
                    hit = Some(*axis);
                }
            };
            if mode == CanvasGizmoMode::Rotate {
                for j in 0..SEGMENTS {
                    let (a, z) = self.ring(i, j);
                    test(a, self.ring(i, j + 1).0, z);
                }
            } else if self.axes[i].length_squared().sqrt() > 12.
                && (p - self.pivot).length_squared().sqrt() > 6.
            {
                test(self.pivot, self.pivot + self.axes[i], self.depth[i]);
            }
        }
        hit
    }
    pub(in crate::canvas_wgpu) fn amount(
        &self,
        object: &CanvasSceneObject,
        axis: Axis,
        mode: CanvasGizmoMode,
        start: [f32; 2],
        current: [f32; 2],
        last: f32,
    ) -> Option<f32> {
        let i = axis_index(axis);
        let from = pixels(start, self.extent) - self.pivot;
        let to = pixels(current, self.extent) - self.pivot;
        let d = self.axes[i];
        let delta = (to - from).dot(d) / d.length_squared().max(1e-6);
        let value = match mode {
            CanvasGizmoMode::Move => {
                return object.gizmo_basis.author_distance(delta * self.metres);
            }
            CanvasGizmoMode::Scale => delta,
            CanvasGizmoMode::Rotate => {
                let (a, b) = (self.axes[(i + 1) % 3], self.axes[(i + 2) % 3]);
                let det = |u: Vec2, w: Vec2| u.x * w.y - u.y * w.x;
                // 侧视退化成线时，以近侧切向位移旋转，避免除零和半圈跳变。
                if det(a, b).abs() < 0.08 * self.radius * self.radius {
                    let tangent = a * self.depth[(i + 2) % 3] - b * self.depth[(i + 1) % 3];
                    (to - from).dot(tangent / tangent.length_squared().sqrt().max(1e-6))
                        / self.radius
                        * 90.
                } else {
                    let angle = |p| det(a, p).atan2(det(p, b));
                    if to.length_squared().sqrt() < 3. {
                        return None;
                    }
                    let raw = (angle(to) - angle(from)).to_degrees();
                    raw + 360. * ((last - raw) / 360.).round()
                }
            }
            CanvasGizmoMode::Hidden => return None,
        };
        value.is_finite().then_some(value)
    }
}
fn axis_index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

fn plane_indices(normal: usize) -> (usize, usize) {
    ((normal + 1) % 3, (normal + 2) % 3)
}

fn determinant(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// 在已证明不退化的投影平行四边形中反解两轴坐标。
fn plane_coordinates(origin: Vec2, u: Vec2, v: Vec2, p: Vec2) -> [f32; 2] {
    let d = determinant(u, v);
    let r = p - origin;
    [determinant(r, v) / d, determinant(u, r) / d]
}

fn pixels([x, y]: [f32; 2], s: Vec2) -> Vec2 {
    Vec2::new(x * s.x, y * s.y)
}
