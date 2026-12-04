//! 无切线贴图域的生成结果：健康 Mikk 面角保留，精确 UV 退化面用一致几何基。
use super::{untextured_tangent, VertexData};
use xor_base::{XorError, XorResult};

/// 仅由没有基础/涂层法线贴图且未提供作者 TANGENT 的分支调用。
/// 退化 UV 不定义贴图切线；Mikk 邻角继承可能跨镜像缝，不可插值混合的 w。
pub(super) fn complete(
    vertices: &VertexData,
    indices: &[u32],
    generated: Vec<Option<[f32; 4]>>,
) -> XorResult<Vec<[f32; 4]>> {
    if generated.len() != indices.len() {
        return Err(XorError::message("Mikk 面角数与原索引不匹配"));
    }
    let mut output = Vec::with_capacity(indices.len());
    for (face, actual) in indices
        .as_chunks::<3>()
        .0
        .iter()
        .zip(generated.as_chunks::<3>().0)
    {
        let uv = face.map(|index| vertices.uvs[index as usize].map(f64::from));
        // f64 精确面积判零；不把接近零的健康作者 UV 当作退化。
        let area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1])
            - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0]);
        if area == 0.0 {
            for &index in face {
                output.push(untextured_tangent(vertices.normals[index as usize]));
            }
            continue;
        }
        let [Some(a), Some(b), Some(c)] = *actual else {
            return Err(XorError::message(
                "非退化 UV 面缺少 Mikk 切线，不能按无贴图退化面补全",
            ));
        };
        if a[3] != b[3] || a[3] != c[3] {
            return Err(XorError::message("非退化 UV 面 Mikk 手性不一致"));
        }
        // 不重新规范化或平均健康角，后续原完整属性重索引继续携带 UV/skin。
        output.extend([a, b, c]);
    }
    Ok(output)
}
