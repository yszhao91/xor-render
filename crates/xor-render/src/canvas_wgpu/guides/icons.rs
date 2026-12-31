//! 元件标识按屏幕尺寸绘制，方向、角度与探针中心来自当前帧快照。
use super::super::views::ViewCamera;
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasProjection};
use ink::{Drawing, Ink};
const GOLD: Ink = [1., 0.79, 0.32, 1.];
const CYAN: Ink = [0.43, 0.91, 1., 1.];
fn xyz([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}
impl Drawing {
    pub(super) fn icons(&mut self, view: &FrameView, scene: &CanvasSceneSnapshot) {
        let cam = view.camera;
        let extent = [view.rect.width, view.rect.height];
        let point = |p| {
            let [x, y] = cam.project(p)?;
            Some(Vec2::new(x * extent[0] as f32, y * extent[1] as f32))
        };
        for light in scene.lights.iter().filter(|l| l.enabled && !l.headlight) {
            let pos = xyz(light.position);
            let Some(p) = point(pos) else { continue };
            let d = xyz(light.direction).normalize_or_zero();
            let line = |a, b| Some((point(a)?, point(b)?));
            match light.kind {
                CanvasLightKind::Directional => {
                    if let Some(tip) = point(pos + d * 1.6) {
                        let delta = tip - p;
                        let len = delta.length_squared().sqrt();
                        if len > 20. {
                            let u = delta / len;
                            let end = p + u * len.min(80.);
                            let side = Vec2::new(-u.y, u.x) * 4.;
                            self.line(p + u * 16., end, 1.6, GOLD);
                            for t in [-1., 1.] {
                                self.line(end, end - u * 8. + side * t, 1.8, GOLD);
                            }
                        }
                    }
                    self.circle(p, 6.5, 2., GOLD);
                    for i in 0..8 {
                        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        let u = Vec2::new(c, s);
                        self.line(p + u * 10., p + u * 13., 2., GOLD);
                    }
                }
                CanvasLightKind::Point => {
                    self.circle(p - Vec2::new(0., 3.), 7.5, 2., GOLD);
                    self.path(p, &[[-5., 3.], [-3., 8.], [3., 8.], [5., 3.]], GOLD);
                    self.path(p, &[[-2., 11.], [2., 11.]], GOLD);
                    self.path(p, &[[-3., -4.], [0., -1.], [3., -4.]], GOLD);
                    for i in -2..=2 {
                        let (s, c) = (i as f32 * 0.8).sin_cos();
                        let u = Vec2::new(s, -c);
                        let o = p - Vec2::new(0., 3.);
                        self.line(o + u * 11., o + u * 14., 1.7, GOLD);
                    }
                }
                CanvasLightKind::Spot => {
                    let a = d
                        .cross(if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X })
                        .normalize_or_zero();
                    let b = d.cross(a);
                    let angle = light.spot_outer_angle_degrees.clamp(1., 89.).to_radians();
                    let r = light.range.min(2.);
                    let rim = |j: usize| {
                        let (sn, cs) = (std::f32::consts::TAU * j as f32 / 48.).sin_cos();
                        pos + (d * angle.cos() + (a * sn + b * cs) * angle.sin()) * r
                    };
                    for j in 0..48 {
                        let col = [1., 0.8, 0.36, 0.8];
                        if let Some((u, v)) = line(rim(j), rim(j + 1)) {
                            self.line(u, v, 1.4, col);
                        }
                        if j % 12 == 0 {
                            if let Some(q) = point(rim(j)) {
                                self.line(p, q, 1.4, col);
                            }
                        }
                    }
                    self.circle(p, 6., 2.2, GOLD);
                    self.circle(p, 2., 2., GOLD);
                }
            }
        }
        let (_, direction, _) = cam.light_depth_camera();
        if let Some(compass) = super::compass::Compass::new(
            [extent[0] as f32, extent[1] as f32],
            xyz(direction),
            cam.up(),
        ) {
            compass.draw(self);
        }
        for emitter in &scene.particle_emitters {
            if emitter.layers.bits() & view.cull_mask == 0 {
                continue;
            }
            if let Some(p) = point(xyz(emitter.position)) {
                let tint = [0.96, 0.52, 0.86, 1.];
                self.path(
                    p,
                    &[[-8., 8.], [0., 3.], [8., 8.], [0., 13.], [-8., 8.]],
                    tint,
                );
                for (x, y, r) in [
                    (-7., -4., 2.4),
                    (1., -11., 3.),
                    (6., -2., 2.),
                    (-1., 0., 1.6),
                ] {
                    self.circle(p + Vec2::new(x, y), r, r, tint);
                }
            }
        }
        for probe in scene.reflection_probes.iter().filter(|p| p.enabled) {
            if let Some(p) = point(xyz(probe.position)) {
                let tint = [0.79, 0.62, 1., 1.];
                self.circle(p, 9., 1.8, tint);
                self.path(p, &[[-9., 0.], [0., 4.], [9., 0.]], tint);
                self.path(p, &[[0., 4.], [0., 9.]], tint);
                self.circle(p + Vec2::new(-3., -3.), 2., 2., tint);
            }
        }
        let Some(source) = scene.camera else { return };
        let Ok(author) = ViewCamera::from_scene(source, extent) else {
            return;
        };
        let Some(p) = point(author.eye()) else { return };
        let (_, axis, [near, far]) = author.light_depth_camera();
        let forward = xyz(axis);
        let right = forward.cross(author.up()).normalize_or_zero();
        let up = right.cross(forward);
        let dist = 1.4f32.max(near).min(far);
        let height = match source.projection {
            CanvasProjection::Perspective {
                vertical_fov_degrees,
                ..
            } => dist * (vertical_fov_degrees.to_radians() * 0.5).tan(),
            CanvasProjection::Orthographic { vertical_size, .. } => vertical_size * 0.5,
        };
        let plane = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)]
            .map(|(x, y)| (right * (x * extent[0] as f32 / extent[1] as f32) + up * y) * height);
        let end = plane.map(|v| point(author.eye() + v + forward * dist));
        let start = if author.is_orthographic() {
            plane.map(|v| point(author.eye() + v + forward * near))
        } else {
            [Some(p); 4]
        };
        for i in 0..4 {
            let k = (i + 1) % 4;
            for (a, b) in [(start[i], end[i]), (end[i], end[k]), (start[i], start[k])] {
                if let (Some(a), Some(b)) = (a, b) {
                    if a != b {
                        self.line(a, b, 1.4, [0.39, 0.86, 1., 0.83]);
                    }
                }
            }
        }
        self.path(
            p,
            &[[-11., -6.], [3., -6.], [3., 6.], [-11., 6.], [-11., -6.]],
            CYAN,
        );
        self.path(p, &[[3., -2.], [11., -6.], [11., 6.], [3., 2.]], CYAN);
        self.path(p, &[[-8., -9.], [-4., -9.]], CYAN);
    }
}
