//! 每笔一个实例，端帽与轮廓由像素距离解析覆盖。无场景网格、材质或阴影批次。
use super::*;
pub(in crate::canvas_wgpu) type Ink = [f32; 4];
pub(super) const IVORY: Ink = [0.96, 0.98, 1., 1.];
pub(super) const AXIS: [Ink; 3] = [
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
pub(in crate::canvas_wgpu) struct Drawing(pub(super) Vec<Stroke>);
impl Drawing {
    pub(in crate::canvas_wgpu) fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Ink) {
        self.mark(a, b, [width * 0.5, 0., 0., 0.], color)
    }
    fn mark(&mut self, a: Vec2, b: Vec2, style: [f32; 4], color: Ink) {
        self.0.push(Stroke {
            ends: [a.x, a.y, b.x, b.y],
            style,
            color,
        });
    }
    pub(in crate::canvas_wgpu) fn square(&mut self, p: Vec2, half: f32, color: Ink) {
        self.mark(p, p, [half, 3., 0., 0.], color);
    }
    pub(in crate::canvas_wgpu) fn circle(&mut self, p: Vec2, r: f32, width: f32, color: Ink) {
        self.mark(p, p, [r, 1., width, 0.], color)
    }
    pub(super) fn path(&mut self, p: Vec2, path: &[[f32; 2]], color: Ink) {
        for ab in path.windows(2) {
            let at = |[x, y]: [f32; 2]| p + Vec2::new(x, y);
            self.line(at(ab[0]), at(ab[1]), 2., color)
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
            if mode == CanvasGizmoMode::Move {
                for i in g.plane_order() {
                    let Some(quad) = g.plane(i) else { continue };
                    let mut color = AXIS[i];
                    color[3] = 0.24;
                    for step in 0..5 {
                        let t = (step as f32 + 0.5) / 5.;
                        self.line(
                            quad[0] + (quad[3] - quad[0]) * t,
                            quad[1] + (quad[2] - quad[1]) * t,
                            3.,
                            color,
                        );
                    }
                    color[3] = 0.88;
                    for j in 0..4 {
                        self.line(quad[j], quad[(j + 1) % 4], 1.55, color);
                    }
                }
            }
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
        if mode == CanvasGizmoMode::Scale {
            self.mark(p, p, [6.5, 3., 0., 0.], IVORY);
        } else {
            self.circle(p, 5.8, 2.1, IVORY);
        }
    }
}
