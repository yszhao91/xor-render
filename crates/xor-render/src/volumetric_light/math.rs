//! 原所有者的math职责；复用同一模型和执行合同。

/// Henyey-Greenstein相位函数
pub(super) fn phase_function(cos_angle: f32, g: f32) -> f32 {
    let g2 = g * g;
    let denom = 1.0 + g2 - 2.0 * g * cos_angle;
    (1.0 - g2) / (4.0 * std::f32::consts::PI * denom.powf(1.5))
}

/// 向量归一化
pub(super) fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = length(v);
    if len > 0.0001 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 0.0, 0.0]
    }
}

/// 向量长度
pub(super) fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// 向量点积
pub(super) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
