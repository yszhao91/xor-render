//! 用f64规范化全部有限f32范围（包括极大/次正规量），生成右手正交逆旋转。
use super::CanvasEnvironmentError;
pub(super) fn normalized(quaternion: [f32; 4]) -> Result<[f32; 4], CanvasEnvironmentError> {
    if quaternion.iter().any(|v| !v.is_finite()) {
        return Err(CanvasEnvironmentError::NonFiniteRotation);
    }
    let values = quaternion.map(f64::from);
    let norm = values.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm == 0.0 {
        return Err(CanvasEnvironmentError::ZeroRotation);
    }
    Ok(values.map(|value| (value / norm) as f32))
}
pub(super) fn inverse_rows(quaternion: [f32; 4]) -> [[f32; 4]; 3] {
    let values = quaternion.map(f64::from);
    let norm = values.iter().map(|v| v * v).sum::<f64>().sqrt();
    let [x, y, z, w] = values.map(|value| value / norm);
    // transpose R(q) = R(conjugate(q))；世界向量映射到环境坐标。
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
            0.0,
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
            0.0,
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
            0.0,
        ],
    ]
    .map(|row| row.map(|value| value as f32))
}
