//! 共享原coarse的f64逆VP边界；屏幕子矩形与全视锥使用同一数值政策。
use rcmg_core::Mat4;
/// 任一非有限/病态/过眼平面的域均拒绝；不得以空盒替代未知。
pub(in crate::canvas_wgpu) fn bounds(vp: Mat4, clip_xy: [[f64; 2]; 2]) -> Option<[[f64; 3]; 2]> {
    bounds_with_depth(vp, clip_xy, [0., 1.])
}

/// 同一个逆VP正文接受显式WebGPU深度子域；未知模型域必须由调用者退回[0,1]。
pub(in crate::canvas_wgpu) fn bounds_with_depth(
    vp: Mat4,
    clip_xy: [[f64; 2]; 2],
    depth: [f64; 2],
) -> Option<[[f64; 3]; 2]> {
    if !depth
        .iter()
        .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        || depth[0] > depth[1]
    {
        return None;
    }
    if !(0..2).all(|i| {
        clip_xy[0][i].is_finite() && clip_xy[1][i].is_finite() && clip_xy[0][i] <= clip_xy[1][i]
    }) {
        return None;
    }
    let cols = [vp.x_axis, vp.y_axis, vp.z_axis, vp.w_axis].map(|v| v.to_array().map(f64::from));
    let mut a = [[0.; 8]; 4];
    for row in 0..4 {
        for col in 0..4 {
            a[row][col] = cols[col][row];
        }
        a[row][row + 4] = 1.;
    }
    let norm = cols.iter().flatten().map(|v| v.abs()).fold(0., f64::max);
    for col in 0..4 {
        let pivot = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        a.swap(col, pivot);
        let p = a[col][col];
        if !p.is_finite() || p.abs() < f64::MIN_POSITIVE {
            return None;
        }
        for value in &mut a[col] {
            *value /= p;
        }
        let pivot_row = a[col];
        for (index, row) in a.iter_mut().enumerate() {
            if index != col {
                let factor = row[col];
                for (value, pivot_value) in row.iter_mut().zip(pivot_row) {
                    *value -= factor * pivot_value;
                }
            }
        }
    }
    let inv_norm = a
        .iter()
        .flat_map(|row| row[4..].iter())
        .map(|v| v.abs())
        .fold(0., f64::max);
    let condition = norm * inv_norm * 16.;
    if !condition.is_finite() || condition > 1e10 {
        return None;
    }
    let mut result = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for z in depth {
        for y in [clip_xy[0][1], clip_xy[1][1]] {
            for x in [clip_xy[0][0], clip_xy[1][0]] {
                let input = [x, y, z, 1.];
                let p: [f64; 4] =
                    std::array::from_fn(|r| (0..4).map(|c| a[r][4 + c] * input[c]).sum());
                if !p.into_iter().all(f64::is_finite) || p[3] <= 0. {
                    return None;
                }
                for i in 0..3 {
                    let value = p[i] / p[3];
                    result[0][i] = result[0][i].min(value);
                    result[1][i] = result[1][i].max(value);
                }
            }
        }
    }
    // 覆盖CPU求逆和既有f32 GPU投影运算的保守余量；病态域已明确fail-open。
    let [lower, upper] = &mut result;
    for (lo, hi) in lower.iter_mut().zip(upper) {
        let scale = lo.abs().max(hi.abs()).max(1.);
        let padding = scale * (128. * f64::EPSILON * condition + 64. * f64::from(f32::EPSILON));
        *lo -= padding;
        *hi += padding;
    }
    result
        .iter()
        .flatten()
        .all(|v| v.is_finite())
        .then_some(result)
}

#[cfg(test)]
mod tests;

/// 原模型八角在同一VP中的深度包围；w可能过零或数值不明时不收紧。
/// 只是一项保守优化，不能证明调用者提供了同Source/同revision范围。
pub(in crate::canvas_wgpu) fn model_depth_range(
    vp: Mat4,
    model: Mat4,
    model_bounds: [[f32; 3]; 2],
) -> Option<[f64; 2]> {
    if !(0..3).all(|i| {
        model_bounds[0][i].is_finite()
            && model_bounds[1][i].is_finite()
            && model_bounds[0][i] <= model_bounds[1][i]
    }) || model.x_axis.w != 0.
        || model.y_axis.w != 0.
        || model.z_axis.w != 0.
        || model.w_axis.w != 1.
    {
        return None;
    }
    let columns =
        |m: Mat4| [m.x_axis, m.y_axis, m.z_axis, m.w_axis].map(|v| v.to_array().map(f64::from));
    let view = columns(vp);
    let object = columns(model);
    let combined = columns(vp * model);
    if [view, object, combined]
        .iter()
        .flatten()
        .flatten()
        .any(|v| !v.is_finite())
    {
        return None;
    }
    let magnitude = [
        f64::from(model_bounds[0][0])
            .abs()
            .max(f64::from(model_bounds[1][0]).abs()),
        f64::from(model_bounds[0][1])
            .abs()
            .max(f64::from(model_bounds[1][1]).abs()),
        f64::from(model_bounds[0][2])
            .abs()
            .max(f64::from(model_bounds[1][2]).abs()),
        1.,
    ];
    let world: [f64; 4] =
        std::array::from_fn(|r| (0..4).map(|c| object[c][r].abs() * magnitude[c]).sum());
    let clip_magnitude: [f64; 4] =
        std::array::from_fn(|r| (0..4).map(|c| view[c][r].abs() * world[c]).sum());
    // 精确绝对和未超过MAX仍不足以保证逐项f32累加不溢出；先留舍入/flush裕量。
    if world.iter().any(|v| {
        !v.is_finite()
            || (*v * (1. + 64. * f64::from(f32::EPSILON)) + 32. * f64::from(f32::MIN_POSITIVE))
                .next_up()
                > f64::from(f32::MAX)
    }) || clip_magnitude.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    // 三个至多4项点积阶段（M*p、VP*world与预合成VP*M），每阶段γ7；
    // 64ε32严格盖住组合误差及此处f64计算。绝对项覆盖各阶段f32次正规flush。
    let error: [f64; 4] = std::array::from_fn(|r| {
        let flush = 32.
            * f64::from(f32::MIN_POSITIVE)
            * (1. + magnitude.iter().sum::<f64>() + (0..4).map(|c| view[c][r].abs()).sum::<f64>());
        (clip_magnitude[r] * (64. * f64::from(f32::EPSILON)) + flush).next_up()
    });
    if error.iter().any(|v| !v.is_finite())
        || clip_magnitude
            .iter()
            .zip(error)
            .any(|(sum, e)| (*sum + e).next_up() > f64::from(f32::MAX))
    {
        return None;
    }
    let mut depth = [f64::INFINITY, f64::NEG_INFINITY];
    for z in [model_bounds[0][2], model_bounds[1][2]] {
        for y in [model_bounds[0][1], model_bounds[1][1]] {
            for x in [model_bounds[0][0], model_bounds[1][0]] {
                let input = [f64::from(x), f64::from(y), f64::from(z), 1.];
                let clip: [f64; 4] =
                    std::array::from_fn(|r| (0..4).map(|c| combined[c][r] * input[c]).sum());
                let w = [
                    (clip[3] - error[3]).next_down(),
                    (clip[3] + error[3]).next_up(),
                ];
                let z = [
                    (clip[2] - error[2]).next_down(),
                    (clip[2] + error[2]).next_up(),
                ];
                if !clip.iter().all(|v| v.is_finite()) || w[0] <= 0. {
                    return None;
                }
                for numerator in z {
                    for denominator in w {
                        let value = numerator / denominator;
                        depth[0] = depth[0].min(value.next_down());
                        depth[1] = depth[1].max(value.next_up());
                    }
                }
            }
        }
    }
    // w全正时，线性分式在凸盒上的极值位于角点；误差用全盒统一上界。
    let depth = [depth[0].max(0.), depth[1].min(1.)];
    (depth.iter().all(|v| v.is_finite()) && depth[0] <= depth[1]).then_some(depth)
}

#[cfg(test)]
mod depth_tests;
