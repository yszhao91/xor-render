//! 将可接收阴影的视锥切片投到光平面。与风摆范围相交，画外投影物仍可影响屏幕。
use super::super::shadow_cascades::ShadowCsmParams;
use super::region::Rect;
use crate::canvas_wgpu::views::FrameView;

/// 半开纹素边界写入逐层签名。切片、偏移或覆盖变化时强制重建完整层。
pub(in crate::canvas_wgpu::scene) fn receiver_footprint(
    view: FrameView,
    p: &ShadowCsmParams,
    i: usize,
    size: u32,
) -> Option<[u32; 4]> {
    if p.counts[1] != size || size == 0 || view.rect.width == 0 || view.rect.height == 0 {
        return None;
    }
    let near = if i == 0 {
        p.fade[2]
    } else {
        p.blend_start[i - 1]
    };
    let far = p.split_far[i];
    let slice = view.camera.frustum_slice(near, far).ok()?;
    let bias = f64::from(p.bias_texel[i][0]) * f64::from(p.bias_texel[i][2]).abs();
    project(
        slice.world_corners,
        p.light_view_projections[i],
        [view.rect.width, view.rect.height],
        size,
        bias,
    )
}

fn project(
    points: [[f64; 3]; 8],
    matrix: [[f32; 4]; 4],
    extent: [u32; 2],
    size: u32,
    bias_m: f64,
) -> Option<[u32; 4]> {
    if !bias_m.is_finite() || bias_m < 0. || (0..4).any(|j| matrix[j][3] != (j == 3) as u8 as f32) {
        return None;
    }
    let mut edges = [0; 4];
    for axis in 0..2 {
        let m = matrix.map(|c| f64::from(c[axis]));
        let sign = if axis == 0 { 1. } else { -1. };
        let mut scale = 1.;
        let mut projected = [0.; 8];
        for (out, point) in projected.iter_mut().zip(points) {
            let terms = [point[0] * m[0], point[1] * m[1], point[2] * m[2], m[3]];
            *out = terms.into_iter().sum::<f64>() * sign;
            if !out.is_finite() {
                return None;
            }
            scale = f64::max(scale, terms.into_iter().map(f64::abs).sum());
        }
        // 每个深度平面上，光坐标是屏幕坐标的仿射函数。取两端最大像素步长，
        // 覆盖 ±0.5 px 抖动与边缘采样，偏移使用实际光矩阵把 m 换算成 NDC。
        let mut guard = 0.0f64;
        for row in projected.chunks_exact(4) {
            let dx = (row[1] - row[0]).abs().max((row[3] - row[2]).abs());
            let dy = (row[2] - row[0]).abs().max((row[3] - row[1]).abs());
            guard = guard.max(dx / f64::from(extent[0]) + dy / f64::from(extent[1]));
        }
        let half = f64::from(size) * 0.5;
        let normal = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt() * bias_m;
        // PCF 与栅格边界外扩三个纹素。抵消误差随原乘法的绝对量增长。
        let pad = 3. + half * (guard + normal + scale * 256. * f64::from(f32::EPSILON));
        if !pad.is_finite() {
            return None;
        }
        let lo = projected.into_iter().fold(f64::INFINITY, f64::min);
        let hi = projected.into_iter().fold(f64::NEG_INFINITY, f64::max);
        edges[axis] = (((1. + lo) * half - pad).floor() as u32).min(size);
        edges[axis + 2] = (((1. + hi) * half + pad).ceil() as u32).min(size);
        if edges[axis] >= edges[axis + 2] {
            return None;
        }
    }
    Some(edges)
}

pub(super) fn clip(r: Rect, receiver: Option<[u32; 4]>) -> Option<Rect> {
    let Some([l, t, bottom_x, bottom_y]) = receiver else {
        return Some(r);
    };
    let x = r.x.max(l);
    let y = r.y.max(t);
    let width = (r.x + r.width).min(bottom_x).saturating_sub(x);
    let height = (r.y + r.height).min(bottom_y).saturating_sub(y);
    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

#[test]
fn offscreen_caster_and_filter_guard_survive_screen_clipping() {
    let m = std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as u8 as f32));
    let slice = std::array::from_fn(|i| {
        [
            if i & 1 == 0 { -0.5 } else { 0.5 },
            if i & 2 == 0 { 0.25 } else { 0.5 },
            (i >> 2) as f64,
        ]
    });
    let bounds = project(slice, m, [640, 320], 1024, 0.01).unwrap();
    assert!(bounds[0] < 248 && bounds[1] < 248 && bounds[2] > 776 && bounds[3] > 392);
    assert!(bounds[0] > 200 && bounds[2] < 820);
    let rect = Rect {
        x: 0,
        y: 260,
        width: 260,
        height: 300,
    };
    let cut = clip(rect, Some(bounds)).unwrap();
    assert_eq!(cut.x + cut.width, 260);
    assert_eq!(cut.y + cut.height, bounds[3]);
    assert!(clip(rect, Some([260, 0, 300, 1024])).is_none());
    assert_eq!(clip(rect, None), Some(rect));
    let mut invalid = m;
    invalid[0][3] = 1.;
    assert!(project(slice, invalid, [640, 320], 1024, 0.).is_none());
}
