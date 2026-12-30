//! 每笔一个实例，端帽与轮廓由像素距离解析覆盖。无场景网格、材质或阴影批次。
use super::*;
pub(super) type Ink = [f32; 4];
pub(super) const IVORY: Ink = [0.96, 0.98, 1., 1.];
const AXIS: [Ink; 3] = [
    [1., 0.30, 0.38, 1.],
    [0.35, 0.94, 0.56, 1.],
    [0.26, 0.67, 1., 1.],
];
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub(super) struct Stroke {
    ends: [f32; 4],
    style: [f32; 4],
    color: Ink,
}
#[derive(Default)]
pub(super) struct Drawing(pub(super) Vec<Stroke>);
impl Drawing {
    pub(super) fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Ink) {
        self.mark(a, b, [width * 0.5, 0., 0., 0.], color)
    }
    fn mark(&mut self, a: Vec2, b: Vec2, style: [f32; 4], color: Ink) {
        self.0.push(Stroke {
            ends: [a.x, a.y, b.x, b.y],
            style,
            color,
        });
    }
    pub(super) fn circle(&mut self, p: Vec2, r: f32, width: f32, color: Ink) {
        self.mark(p, p, [r, 1., width, 0.], color)
    }
    pub(super) fn path(&mut self, p: Vec2, path: &[[f32; 2]], color: Ink) {
        for ab in path.windows(2) {
            let at = |[x, y]: [f32; 2]| p + Vec2::new(x, y);
            self.line(at(ab[0]), at(ab[1]), 2., color)
        }
    }
    /// 右下角仅表达方位。正端标明 XYZ，负端为空心点。
    pub(super) fn compass(&mut self, view: &FrameView) {
        if view.rect.width < 250 || view.rect.height < 220 {
            return;
        }
        let p = Vec2::new(view.rect.width as f32 - 62., view.rect.height as f32 - 64.);
        let up = view.camera.up();
        let (_, [x, y, z], _) = view.camera.light_depth_camera();
        let f = Vec3::new(x, y, z);
        let right = f.cross(up).normalize_or_zero();
        let top = right.cross(f);
        let dirs = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| Vec2::new(v.dot(right), -v.dot(top)) * 36.);
        let mut order = [0, 1, 2];
        let z = [x, y, z];
        order.sort_by(|&a, &b| z[b].total_cmp(&z[a]));
        for i in order {
            let d = dirs[i];
            if d.length_squared() < 25. {
                continue;
            }
            let mut color = AXIS[i];
            color[3] = 0.55;
            self.line(p, p - d, 1.3, color);
            self.circle(p - d, 4., 1.6, color);
            self.line(p, p + d, 2.1, AXIS[i]);
        }
        self.circle(p, 3., 3., IVORY);
        for i in order {
            let q = p + dirs[i];
            self.circle(q, 9., 10., AXIS[i]);
            let dark = [0.06, 0.10, 0.18, 1.];
            match i {
                0 => {
                    self.path(q, &[[-3., -4.], [3., 4.]], dark);
                    self.path(q, &[[3., -4.], [-3., 4.]], dark);
                }
                1 => {
                    self.path(q, &[[-3., -4.], [0., 0.], [3., -4.]], dark);
                    self.path(q, &[[0., 0.], [0., 4.]], dark);
                }
                _ => self.path(q, &[[-3., -4.], [3., -4.], [-3., 4.], [3., 4.]], dark),
            }
        }
    }
    pub(super) fn gizmo(&mut self, g: layout::Layout, mode: CanvasGizmoMode) {
        let p = g.pivot;
        if mode == CanvasGizmoMode::Rotate {
            self.circle(p, g.radius + 8., 1.4, [0.84, 0.9, 1., 0.8]);
            for back in [true, false] {
                for (i, mut color) in AXIS.into_iter().enumerate() {
                    if back {
                        color[3] = 0.48;
                    }
                    for j in 0..layout::SEGMENTS {
                        let (a, z) = g.ring(i, j);
                        if (z < 0.) == back {
                            self.line(a, g.ring(i, j + 1).0, if back { 1.65 } else { 3.4 }, color);
                        }
                    }
                }
            }
        } else {
            let mut order = [0usize, 1, 2];
            order.sort_by(|&a, &b| g.depth[a].total_cmp(&g.depth[b]));
            for i in order {
                let d = g.axes[i];
                let len = d.length_squared().sqrt();
                if len <= 12. {
                    continue;
                }
                let u = d / len;
                let tip = p + d;
                self.line(p, tip - u * 7., 3.6, AXIS[i]);
                if mode == CanvasGizmoMode::Move {
                    self.mark(tip - u * 16., tip, [6.4, 2., 0., 0.], AXIS[i]);
                } else {
                    self.mark(tip, tip, [6.2, 3., 0., 0.], AXIS[i]);
                }
            }
        }
        self.circle(p, 5.8, 2.1, IVORY);
    }
}
