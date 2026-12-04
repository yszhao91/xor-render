//! 完整UV0/UV1/面角切线元组去重，第二UV缝不能被合并。
use super::*;
use std::collections::HashMap;
pub(super) fn complete(
    vertices: &VertexData,
    indices: &[u32],
    tangents: &[[f32; 4]],
    skin: Option<&[ModelSkinVertex]>,
) -> XorResult<(VertexData, Vec<u32>, Option<Vec<ModelSkinVertex>>)> {
    if skin.is_some() {
        reindex::<30>(vertices, indices, tangents, skin)
    } else {
        reindex::<14>(vertices, indices, tangents, None)
    }
}
fn reindex<const N: usize>(
    vertices: &VertexData,
    indices: &[u32],
    tangents: &[[f32; 4]],
    skin: Option<&[ModelSkinVertex]>,
) -> XorResult<(VertexData, Vec<u32>, Option<Vec<ModelSkinVertex>>)> {
    let mut output = VertexData {
        positions: Vec::new(),
        normals: Vec::new(),
        tangents: Vec::new(),
        uvs: Vec::new(),
        uv1: Vec::new(),
    };
    let mut skin_output = skin.map(|_| Vec::new());
    let mut unique = HashMap::<[u32; N], u32>::new();
    let mut result = Vec::with_capacity(indices.len());
    for (&source, &tangent) in indices.iter().zip(tangents) {
        let source = source as usize;
        if tangent.iter().any(|v| !v.is_finite()) {
            return Err(XorError::message("生成切线包含非有限结果"));
        }
        let mut key = [0; N];
        key[0..3].copy_from_slice(&vertices.positions[source].map(f32::to_bits));
        key[3..6].copy_from_slice(&vertices.normals[source].map(f32::to_bits));
        key[6..8].copy_from_slice(&vertices.uvs[source].map(f32::to_bits));
        key[8..12].copy_from_slice(&tangent.map(f32::to_bits));
        if !vertices.uv1.is_empty() {
            key[12..14].copy_from_slice(&vertices.uv1[source].map(f32::to_bits));
        }
        if let Some(rows) = skin {
            let row = rows[source];
            key[14..22].copy_from_slice(&row.joints.map(u32::from));
            key[22..30].copy_from_slice(&row.weights.map(f32::to_bits));
        }
        if let Some(&index) = unique.get(&key) {
            result.push(index);
            continue;
        }
        let index = u32::try_from(output.positions.len())
            .map_err(|_| XorError::message("派生顶点超过u32索引范围"))?;
        unique.insert(key, index);
        result.push(index);
        output.positions.push(vertices.positions[source]);
        output.normals.push(vertices.normals[source]);
        output.uvs.push(vertices.uvs[source]);
        if !vertices.uv1.is_empty() {
            output.uv1.push(vertices.uv1[source]);
        }
        output.tangents.push(tangent);
        if let Some(rows) = skin {
            skin_output
                .as_mut()
                .expect("成对skin输出")
                .push(rows[source]);
        }
    }
    Ok((output, result, skin_output))
}
