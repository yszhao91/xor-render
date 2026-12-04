//! 原Mikk的f32角权重可能归零：只恢复有唯一贡献的生成零方向，不替换健康结果。
use super::super::{ModelTangentPolicy, VertexData};
use xor_base::{XorError, XorResult};

pub(super) fn is_zero(tangent: [f32; 4]) -> bool {
    tangent[..3].iter().all(|&v| v == 0.0)
}

/// Some不是有效框架证明；非法生成值不能流入候选或等到节点变换后才失败。
pub(super) fn validate_generated(
    vertices: &VertexData,
    indices: &[u32],
    generated: &[Option<[f32; 4]>],
    policy: ModelTangentPolicy,
) -> XorResult<usize> {
    if generated.len() != indices.len() {
        return Err(XorError::message("Mikk面角结果数量不符"));
    }
    let mut zeros = 0;
    for (corner, tangent) in generated.iter().enumerate() {
        let Some(tangent) = tangent else { continue };
        if tangent.iter().any(|v| !v.is_finite()) || tangent[3].abs() != 1.0 {
            return Err(XorError::message("Mikk生成切线的有限值/手性无效"));
        }
        if is_zero(*tangent) {
            if policy != ModelTangentPolicy::CompleteGeneratedDegenerate {
                return Err(XorError::message(format!(
                    "Mikk生成零切线：面{}角{}；当前策略不能恢复数值退化",
                    corner / 3,
                    corner % 3
                )));
            }
            zeros += 1;
            continue;
        }
        let t = [tangent[0], tangent[1], tangent[2]].map(f64::from);
        let n = vertices.normals[indices[corner] as usize].map(f64::from);
        let cosine = dot(t, n) / (dot(t, t) * dot(n, n)).sqrt();
        if !cosine.is_finite() || cosine.abs() > 0.001 {
            return Err(XorError::message("Mikk生成切线与法线不正交"));
        }
    }
    Ok(zeros)
}

/// 调用方已证明非零UV、有面积的几何以及精确PN/UV仅一个incident角。
/// 单贡献的正角权重在最终规范化中抵消，保留原Mikk手性，不用任意几何轴。
pub(super) fn recover(
    vertices: &VertexData,
    face: &[u32; 3],
    corner: usize,
    sign: f32,
) -> XorResult<[f32; 4]> {
    let p = face.map(|i| vertices.positions[i as usize].map(f64::from));
    let uv = face.map(|i| vertices.uvs[i as usize].map(f64::from));
    let e1: [f64; 3] = core::array::from_fn(|i| p[1][i] - p[0][i]);
    let e2: [f64; 3] = core::array::from_fn(|i| p[2][i] - p[0][i]);
    let u1 = uv[1][0] - uv[0][0];
    let v1 = uv[1][1] - uv[0][1];
    let u2 = uv[2][0] - uv[0][0];
    let v2 = uv[2][1] - uv[0][1];
    let determinant = u1 * v2 - v1 * u2;
    if !determinant.is_finite() || determinant == 0.0 {
        return Err(XorError::message("生成零方向不具备非零作者UV导数"));
    }
    // 省略共同正比例1/abs(det)后方向等价，可避免合法极小UV造成除法放大。
    let derivative: [f64; 3] =
        core::array::from_fn(|i| (e1[i] * v2 - e2[i] * v1) * determinant.signum());
    let n = vertices.normals[face[corner] as usize].map(f64::from);
    let normal_square = dot(n, n);
    if !normal_square.is_finite() || normal_square == 0.0 {
        return Err(XorError::message("生成零方向的作者法线无效"));
    }
    positive_weight(p, corner, n, normal_square)?;
    let along_normal = dot(derivative, n) / normal_square;
    let projected: [f64; 3] = core::array::from_fn(|i| derivative[i] - n[i] * along_normal);
    let maximum = projected.iter().map(|v| v.abs()).fold(0.0, f64::max);
    if !maximum.is_finite() || maximum == 0.0 {
        return Err(XorError::message("作者UV导数投影后无有效切线方向"));
    }
    let scaled = projected.map(|v| v / maximum);
    let length = dot(scaled, scaled).sqrt();
    let xyz = scaled.map(|v| (v / length) as f32);
    Ok([xyz[0], xyz[1], xyz[2], sign])
}

/// 更高精度中仍然零权重属于真正退化，不能借导数给它贴上“精度恢复”标签。
fn positive_weight(p: [[f64; 3]; 3], corner: usize, n: [f64; 3], ns: f64) -> XorResult<()> {
    let mut projected = [[0.0; 3]; 2];
    for (edge, other) in [(corner + 1) % 3, (corner + 2) % 3].into_iter().enumerate() {
        let direction: [f64; 3] = core::array::from_fn(|i| p[other][i] - p[corner][i]);
        let along = dot(direction, n) / ns;
        let value: [f64; 3] = core::array::from_fn(|i| direction[i] - n[i] * along);
        let maximum = value.iter().map(|v| v.abs()).fold(0.0, f64::max);
        if !maximum.is_finite() || maximum == 0.0 {
            return Err(XorError::message(
                "生成零方向的incident边在作者切平面投影为零",
            ));
        }
        projected[edge] = value.map(|v| v / maximum);
    }
    let [a, b] = projected;
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let angle = dot(cross, cross).sqrt().atan2(dot(a, b));
    if !angle.is_finite() || angle <= 0.0 {
        return Err(XorError::message(
            "生成零方向的f64角权重仍为零，不能数值恢复",
        ));
    }
    Ok(())
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
