use rcmg_core::Mat4;
use rcmg_game::DVec4;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Bounds {
    #[serde(rename = "box")]
    pub(super) oriented_box: Option<[f64; 12]>,
    pub(super) sphere: Option<[f64; 4]>,
    pub(super) region: Option<serde_json::Value>,
}

pub(super) fn matrix(values: Option<[f64; 16]>) -> Result<Mat4<f64>, String> {
    let Some(v) = values else {
        return Ok(Mat4::IDENTITY);
    };
    if v.iter().any(|x| !x.is_finite()) || [v[3], v[7], v[11], v[15]] != [0., 0., 0., 1.] {
        return Err("瓦片变换必须是有限仿射矩阵".into());
    }
    Ok(Mat4::from_cols(
        DVec4::new(v[0], v[1], v[2], v[3]),
        DVec4::new(v[4], v[5], v[6], v[7]),
        DVec4::new(v[8], v[9], v[10], v[11]),
        DVec4::new(v[12], v[13], v[14], v[15]),
    ))
}

/// 用现有泛型矩阵核处理世界变换；不复制乘法算法。
pub(super) fn point(matrix: Mat4<f64>, xyz: [f64; 3]) -> [f64; 3] {
    let p = matrix * DVec4::new(xyz[0], xyz[1], xyz[2], 1.0);
    [p.x, p.y, p.z]
}

/// 谱范数的保守上界；对角缩放精确，旋转/剪切保持保守而不低估误差。
pub(super) fn scale(matrix: Mat4<f64>) -> f64 {
    let columns = [matrix.x_axis, matrix.y_axis, matrix.z_axis];
    let norm_one = columns
        .iter()
        .map(|v| v.x.abs() + v.y.abs() + v.z.abs())
        .fold(0.0, f64::max);
    let norm_inf = [
        columns.iter().map(|v| v.x.abs()).sum::<f64>(),
        columns.iter().map(|v| v.y.abs()).sum::<f64>(),
        columns.iter().map(|v| v.z.abs()).sum::<f64>(),
    ]
    .into_iter()
    .fold(0.0, f64::max);
    norm_one.sqrt() * norm_inf.sqrt()
}

pub(super) fn sphere(bounds: &Bounds, transform: Mat4<f64>) -> Result<([f64; 3], f64), String> {
    if bounds.region.is_some() || bounds.oriented_box.is_some() == bounds.sphere.is_some() {
        return Err("当前瓦片范围须唯一使用 box 或 sphere；region 尚未接入".into());
    }
    if let Some(b) = bounds.sphere {
        if b.iter().any(|x| !x.is_finite()) || b[3] < 0.0 {
            return Err("瓦片球无效".into());
        }
        return Ok((
            point(transform, [b[0], b[1], b[2]]),
            b[3] * scale(transform),
        ));
    }
    let b = bounds.oriented_box.as_ref().unwrap();
    if b.iter().any(|x| !x.is_finite()) {
        return Err("瓦片包围盒无效".into());
    }
    let center = point(transform, [b[0], b[1], b[2]]);
    let mut radius: f64 = 0.0;
    for mask in 0..8 {
        let sign: [f64; 3] = std::array::from_fn(|i| if mask & (1 << i) == 0 { -1. } else { 1. });
        // 变换半轴向量，避免巨大平移量导致角点相减丢失精度。
        let half: [f64; 3] =
            std::array::from_fn(|i| sign[0] * b[3 + i] + sign[1] * b[6 + i] + sign[2] * b[9 + i]);
        let delta = transform * DVec4::new(half[0], half[1], half[2], 0.0);
        radius = radius.max(delta.x.hypot(delta.y).hypot(delta.z));
    }
    Ok((center, radius))
}
