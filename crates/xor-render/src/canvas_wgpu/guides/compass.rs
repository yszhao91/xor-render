//! 方位标的绘制和命中共用布局，正交轴端和等轴测入口都可点击。
use super::{
    ink::{Drawing, AXIS, IVORY},
    Vec2, Vec3,
};
use crate::canvas_scene::CanvasStandardView as View;

pub(in crate::canvas_wgpu) struct Compass {
    center: Vec2,
    extent: Vec2,
    axes: [Vec2; 3],
    order: [usize; 3],
}

const VIEWS: [[View; 2]; 3] = [
    [View::Left, View::Right],
    [View::Bottom, View::Top],
    [View::Back, View::Front],
];

impl Compass {
    pub(in crate::canvas_wgpu) fn new(
        [width, height]: [f32; 2],
        forward: Vec3,
        up: Vec3,
    ) -> Option<Self> {
        if width < 250. || height < 220. {
            return None;
        }
        let center = Vec2::new(width - 62., height - 64.);
        let right = forward.cross(up).normalize_or_zero();
        let top = right.cross(forward);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| {
            let projected = Vec2::new(axis.dot(right), -axis.dot(top)) * 36.;
            // 沿轴看时用对角位置保留两个轴端，正反视图仍可互相切换。
            if projected.length_squared() < 25. {
                Vec2::new(19., -19.)
            } else {
                projected
            }
        });
        let depth = [forward.x, forward.y, forward.z];
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| depth[b].abs().total_cmp(&depth[a].abs()));
        Some(Self {
            center,
            extent: Vec2::new(width, height),
            axes,
            order,
        })
    }

    pub(in crate::canvas_wgpu) fn hit(&self, [x, y]: [f32; 2]) -> Option<View> {
        let p = Vec2::new(x * self.extent.x, y * self.extent.y);
        let distance = |q: Vec2| (p - q).length_squared();
        if distance(self.center) <= 36. {
            return Some(View::Isometric);
        }
        self.order
            .into_iter()
            .rev()
            .flat_map(|i| {
                let d = self.axes[i];
                [
                    (VIEWS[i][1], distance(self.center + d), 100.),
                    (VIEWS[i][0], distance(self.center - d), 49.),
                ]
            })
            .filter(|&(_, d, max)| d <= max)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(v, _, _)| v)
    }

    pub(super) fn draw(&self, drawing: &mut Drawing) {
        let p = self.center;
        for i in self.order {
            let d = self.axes[i];
            let mut color = AXIS[i];
            color[3] = 0.68;
            drawing.line(p, p - d, 1.3, color);
            drawing.line(p, p + d, 2.1, AXIS[i]);
        }
        drawing.circle(p, 5., 1.6, IVORY);
        for i in self.order {
            let q = p + self.axes[i];
            let n = p - self.axes[i];
            drawing.circle(n, 6., 1.6, AXIS[i]);
            drawing.path(n, &[[-2.4, 0.], [2.4, 0.]], AXIS[i]);
            drawing.circle(q, 9., 10., AXIS[i]);
            let dark = [0.06, 0.10, 0.18, 1.];
            match i {
                0 => {
                    drawing.path(q, &[[-3., -4.], [3., 4.]], dark);
                    drawing.path(q, &[[3., -4.], [-3., 4.]], dark);
                }
                1 => {
                    drawing.path(q, &[[-3., -4.], [0., 0.], [3., -4.]], dark);
                    drawing.path(q, &[[0., 0.], [0., 4.]], dark);
                }
                _ => drawing.path(q, &[[-3., -4.], [3., -4.], [-3., 4.], [3., 4.]], dark),
            }
        }
    }
}
