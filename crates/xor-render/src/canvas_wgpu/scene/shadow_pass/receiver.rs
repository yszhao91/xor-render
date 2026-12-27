//! 级联接收范围。只投影接收点可能读取的阴影纹素，不拿相机可见性筛掉画外投影物。
use super::super::{
    bounds::SceneAabb, shadow_cascades::ShadowCsmParams, shadow_casters::ShadowCasterRouteInput,
    SceneRenderer,
};
use crate::canvas_wgpu::views::FrameViewsPlan;

impl SceneRenderer {
    pub(super) fn prepare_receiver_bands(
        &self,
        views: &FrameViewsPlan,
        routes: &mut [ShadowCasterRouteInput],
    ) {
        if routes.is_empty()
            || !self.config.uses_shadow_cascades()
            || !self
                .pipelines
                .split
                .as_ref()
                .is_some_and(|p| p.layer_windows)
            || !self.mesh.skinning.actors.is_empty()
            || !self.mesh.dynamic_draw_bounds.is_empty()
        {
            return;
        }
        // 原场景树已经合并最大风摆范围。没有可用包围盒则继续整层筛选。
        let Some(root) = self.bounds.root() else {
            return;
        };
        for (family, geometry) in self
            .shadow_families
            .families()
            .zip(self.shadow_geometry.families())
        {
            let Some(view) = views
                .views()
                .iter()
                .find(|v| v.output_slot == family.representative_view)
            else {
                continue;
            };
            let (eye, _, _) = view.camera.light_depth_camera();
            for route in routes
                .iter_mut()
                .filter(|r| r.key.family_slot == geometry.family_slot)
            {
                let index = route.key.cascade_index as usize;
                if route.light_view_projection == geometry.params.light_view_projections[index] {
                    route.receiver = band(&geometry.params, index, eye, root).unwrap_or_default();
                }
            }
        }
    }
}

// 在灯光的 XY 平面选方向 (a,b)，让投影坐标沿相机深度变化。
// 正交矩阵每列的前两项为灯光 XY。所有沿光线重合的点具有相同坐标。
// 不依赖太阳的朝向约定；用实际上传的 f32 系数重算残差在整棵场景树上的界。
fn band(p: &ShadowCsmParams, i: usize, eye: [f32; 3], root: SceneAabb) -> Option<[u32; 4]> {
    let m = p.light_view_projections[i].map(|c| c.map(f64::from));
    let f = p.camera_forward.map(f64::from);
    let near = if i == 0 {
        p.fade[2]
    } else {
        p.blend_start[i - 1]
    };
    let far = p.split_far[i];
    let size = f64::from(p.counts[1]);
    // 场景树给出的静态矩阵乘法误差若可用就叠加。风动使用原来扩张后的视锥边界和下方的尺度容差。
    let extra = root.occlusion_padding.map_or(0., f64::from);
    let mut best = None;
    let mut cost = 2.0;
    // 依次消去两轴误差，取覆盖整个接收域且占阴影图比例最小的带。
    for (j, k) in [(0, 2), (0, 1), (1, 2)] {
        let d = m[j][0] * m[k][1] - m[k][0] * m[j][1];
        if d == 0.0 {
            continue;
        }
        let a = ((f[j] * m[k][1] - f[k] * m[j][1]) / d) as f32;
        let b = ((m[j][0] * f[k] - m[k][0] * f[j]) / d) as f32;
        let (x, y) = (f64::from(a), f64::from(b));
        let span = x.abs() + y.abs();
        if !span.is_finite() || span == 0.0 {
            continue;
        }
        let mut lo = f64::from(near);
        let mut hi = f64::from(far);
        let mut bias = 0.0;
        let mut scale = 1.0 + f64::from(far).abs() + span;
        for axis in 0..4 {
            let col = m[axis];
            let n = x * col[0] + y * col[1];
            let (min, max, offset, residual) = if axis < 3 {
                let offset = f64::from(eye[axis]) * f[axis];
                bias += n * n;
                (
                    f64::from(root.minimum[axis]) - extra,
                    f64::from(root.maximum[axis]) + extra,
                    offset,
                    n - f[axis],
                )
            } else {
                (1.0, 1.0, 0.0, n)
            };
            if !min.is_finite() || !max.is_finite() || min > max {
                return None;
            }
            lo += offset + (min * residual).min(max * residual);
            hi += offset + (min * residual).max(max * residual);
            scale += offset.abs()
                + min.abs().max(max.abs())
                    * ((x * col[0]).abs() + (y * col[1]).abs() + f[axis].abs());
        }
        // 最大法线偏移（m）、双线性 PCF 每轴两个纹素，再留出世界到裁剪坐标运算及栅格舍入。
        let padding =
            bias.sqrt() * f64::from(p.bias_texel[i][0]) * f64::from(p.bias_texel[i][2]).abs()
                + 5.0 * span / size
                + scale * 128.0 * f64::from(f32::EPSILON);
        let (l, h) = ((lo - padding) as f32, (hi + padding) as f32);
        let width = (f64::from(h).min(span) - f64::from(l).max(-span)) / span;
        if l.is_finite() && h.is_finite() && l < h && width < cost {
            cost = width;
            best = Some([a, b, l, h].map(f32::to_bits));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;
    #[test]
    fn filter_retains_blend_guard_and_offscreen_occluders() {
        let mut p = ShadowCsmParams::zeroed();
        p.counts = [2, 1024, 0, 0];
        p.camera_forward = [0., 0., 1., 0.];
        p.blend_start[0] = 8.;
        p.split_far = [10., 30., 0., 0.];
        p.bias_texel[1] = [0.125, 0.01, 2., 0.];
        // 相机朝 +Z。灯光斜射，沿 Y、Z 同向移动不改变阴影 XY。
        p.light_view_projections[1] = [
            [0.01, 0., 0., 0.],
            [0., -0.01, 0.01, 0.],
            [0., 0.01, 0.01, 0.],
            [0., 0., 0., 1.],
        ];
        let root = SceneAabb {
            occlusion_padding: Some(0.),
            minimum: [-100., -2., -100.],
            maximum: [100., 2., 100.],
        };
        let [a, b, lo, hi] = band(&p, 1, [0.; 3], root).unwrap().map(f32::from_bits);
        let contains = |x: f32, y: f32, z: f32| {
            let t = a * x * 0.01 + b * (z - y) * 0.01;
            (lo..=hi).contains(&t)
        };
        for z in [8., 30.] {
            for y in [-2., 2.] {
                for offset in [-0.6, 0.6] {
                    assert!(contains(0., y, z + offset));
                    assert!(contains(0., y - 20., z + offset - 20.));
                }
            }
        }
        assert!(!contains(0., 0., 0.));
        assert!(!contains(0., 0., 40.));
        p.light_view_projections[1] = [[0.; 4]; 4];
        assert_eq!(band(&p, 1, [0.; 3], root), None);
    }
}
