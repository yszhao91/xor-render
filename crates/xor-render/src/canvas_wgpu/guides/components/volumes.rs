//! 物理体积、显式附件连接以及局部灯影响范围。
use super::*;

const COLLIDER: Ink = [0.40, 1., 0.67, 0.90];
const SENSOR: Ink = [1., 0.62, 0.95, 0.90];

impl<C: InteractionCamera> Projector<'_, C> {
    fn ring(&mut self, center: Vec3, a: Vec3, b: Vec3, color: Ink) {
        if self.ink.is_none() {
            return;
        }
        let point = |i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos();
            center + a * c + b * s
        };
        for i in 0..48 {
            self.line(point(i), point(i + 1), 1.45, color);
        }
    }
    pub(super) fn light(&mut self, l: &CanvasSceneLight, editable: bool) {
        let p = v(l.position);
        let range = l.range;
        let step = (range * 0.06).max(0.002);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        match l.kind {
            CanvasLightKind::Directional => {}
            CanvasLightKind::Point => {
                for i in 0..3 {
                    self.ring(p, axes[i] * range, axes[(i + 1) % 3] * range, GOLD);
                }
                if editable {
                    self.handle(
                        Property::LightRange,
                        step,
                        axes.into_iter()
                            .flat_map(|axis| [-axis, axis])
                            .map(|axis| (p + axis * range, p + axis * (range + step))),
                        GOLD,
                    );
                }
            }
            CanvasLightKind::Spot => {
                let d = v(l.direction).normalize_or_zero();
                let a = d
                    .cross(if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X })
                    .normalize_or_zero();
                let b = d.cross(a);
                let angle = l.spot_outer_angle_degrees;
                let rim = |q: Vec3, degrees: f32| {
                    let (s, c) = degrees.to_radians().sin_cos();
                    p + (d * c + q * s) * range
                };
                let (s, c) = angle.to_radians().sin_cos();
                self.ring(p + d * (c * range), a * (s * range), b * (s * range), GOLD);
                for q in [a, -a, b, -b] {
                    self.line(p, rim(q, angle), 1.35, GOLD);
                }
                self.line(p, p + d * range, 1.2, [1., 0.8, 0.4, 0.54]);
                if editable {
                    self.handle(
                        Property::LightRange,
                        step,
                        [(p + d * range, p + d * (range + step))],
                        GOLD,
                    );
                    let step = if angle >= 88. { -1. } else { 1. };
                    self.handle(
                        Property::SpotOuterAngle,
                        step,
                        [a, -a, b, -b].map(|q| (rim(q, angle), rim(q, angle + step))),
                        [1., 0.51, 0.31, 1.],
                    );
                }
            }
        }
    }
    pub(super) fn volumes(&mut self, selection: &CanvasEditorGuideSelection) {
        use crate::canvas_scene::CanvasColliderGuideShape as Shape;
        if let Some([parent, mount]) = selection.attachment {
            let color = [1., 0.54, 0.36, 0.92];
            self.line(v(parent), v(mount), 2., color);
            self.mark(v(parent), color);
            self.mark(v(mount), color);
        }
        for collider in &selection.colliders {
            let p = v(collider.center);
            let q = crate::canvas_scene::canvas_gizmo_rotation(collider.rotation_degrees);
            let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|d| q.mul_vec3(d));
            let color = if collider.sensor { SENSOR } else { COLLIDER };
            match collider.shape {
                Shape::Box { half: [hx, hy, hz] } => {
                    let corners: [Vec3; 8] = std::array::from_fn(|i| {
                        let sign = |bit| if i & bit == 0 { -1. } else { 1. };
                        p + x * (sign(1) * hx) + y * (sign(2) * hy) + z * (sign(4) * hz)
                    });
                    for i in 0..8 {
                        for bit in [1, 2, 4] {
                            if i & bit == 0 {
                                self.line(corners[i], corners[i | bit], 1.7, color);
                            }
                        }
                    }
                }
                Shape::Sphere { radius: r } => {
                    self.ring(p, x * r, y * r, color);
                    self.ring(p, x * r, z * r, color);
                    self.ring(p, y * r, z * r, color);
                }
                Shape::Capsule {
                    radius: r,
                    half_height: h,
                } => {
                    for side in [1., -1.] {
                        let end = p + y * (side * h);
                        self.ring(end, x * r, z * r, color);
                        for axis in [x, z] {
                            let point = |i| {
                                let (s, c) = (i as f32 * std::f32::consts::PI / 24.).sin_cos();
                                end + axis * (r * c) + y * (side * r * s)
                            };
                            for i in 0..24 {
                                self.line(point(i), point(i + 1), 1.5, color);
                            }
                        }
                    }
                    for axis in [x, -x, z, -z] {
                        self.line(p + axis * r - y * h, p + axis * r + y * h, 1.45, color);
                    }
                }
            }
        }
    }
}
