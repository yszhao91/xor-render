//! 几何基数值助手；缺失UV只生成确定性基，不冒称Mikk。
use super::*;
/// f64中间量避免合法f32坐标的叉积平方溢出；退化几何不能默认为向上法线。
pub(super) fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> XorResult<[f32; 3]> {
    let ab: [f64; 3] = core::array::from_fn(|axis| f64::from(b[axis]) - f64::from(a[axis]));
    let ac: [f64; 3] = core::array::from_fn(|axis| f64::from(c[axis]) - f64::from(a[axis]));
    normalize64([
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ])
}
pub(super) fn normalize(value: [f32; 3]) -> XorResult<[f32; 3]> {
    normalize64(value.map(f64::from))
}
fn normalize64(value: [f64; 3]) -> XorResult<[f32; 3]> {
    let length = value.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !length.is_finite() || length == 0.0 {
        return Err(XorError::message("法线/切线为零、非有限或三角形退化"));
    }
    Ok(value.map(|v| (v / length) as f32))
}

/// 无UV未贴图表面的确定性正交基；这是几何基，不冒充MikkTSpace计算结果。
pub(in crate::importers::model_importer) fn untextured_tangent(normal: [f32; 3]) -> [f32; 4] {
    let axis = (0..3)
        .min_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
        .unwrap();
    let basis: [f32; 3] = core::array::from_fn(|index| if index == axis { 1.0 } else { 0.0 });
    let tangent = normalize([
        basis[1] * normal[2] - basis[2] * normal[1],
        basis[2] * normal[0] - basis[0] * normal[2],
        basis[0] * normal[1] - basis[1] * normal[0],
    ])
    .expect("已验证单位法线与最不平行轴的叉积非零");
    [tangent[0], tangent[1], tangent[2], 1.0]
}
