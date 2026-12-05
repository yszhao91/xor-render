//! 正交/透视/裁剪统一用实际VP的有理Jacobian上界；不读模拟可见性结果。
use crate::canvas_wgpu::views::FrameView;
use rcmg_core::Mat4;
fn columns(m: Mat4) -> [[f64; 4]; 4] {
    [
        m.x_axis.to_array(),
        m.y_axis.to_array(),
        m.z_axis.to_array(),
        m.w_axis.to_array(),
    ]
    .map(|v| v.map(f64::from))
}
pub(super) fn texels_per_pixel(
    density: f64,
    bounds: [[f64; 3]; 2],
    model: Mat4,
    view: FrameView,
) -> Option<f64> {
    let a = columns(model);
    let vp = columns(view.camera.view_projection());
    let norm1 = (0..3)
        .map(|c| (0..3).map(|r| a[c][r].abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let norm_inf = (0..3)
        .map(|r| (0..3).map(|c| a[c][r].abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let stretch = (norm1 * norm_inf).sqrt();
    if !stretch.is_finite() || stretch <= 0.0 {
        return None;
    }
    let mut wmin = f64::INFINITY;
    let mut wmax = 0.0f64;
    let mut xymax = [0.0f64; 2];
    for corner in 0..8 {
        let p: [f64; 4] = [
            bounds[corner & 1][0],
            bounds[(corner >> 1) & 1][1],
            bounds[(corner >> 2) & 1][2],
            1.0,
        ];
        let world: [f64; 4] = std::array::from_fn(|r| (0..4).map(|c| a[c][r] * p[c]).sum());
        let clip: [f64; 4] = std::array::from_fn(|r| (0..4).map(|c| vp[c][r] * world[c]).sum());
        if clip.iter().any(|n| !n.is_finite()) || clip[3] <= 0.0 {
            return None;
        }
        wmin = wmin.min(clip[3]);
        wmax = wmax.max(clip[3]);
        for axis in 0..2 {
            xymax[axis] = xymax[axis].max(clip[axis].abs());
        }
    }
    let pixels = [
        f64::from(view.rect.width) * 0.5,
        f64::from(view.rect.height) * 0.5,
    ];
    let norm_sq = (0..2)
        .map(|r| {
            (0..3)
                .map(|c| {
                    let bound = (vp[c][r].abs() * wmax + xymax[r] * vp[c][3].abs()) / (wmin * wmin)
                        * pixels[r];
                    bound * bound
                })
                .sum::<f64>()
        })
        .sum::<f64>();
    let result = density / (stretch * (2.0 * norm_sq).sqrt());
    (result.is_finite() && result > 0.0).then_some(result)
}
