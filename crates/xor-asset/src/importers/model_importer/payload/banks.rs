//! 原几何与morph连续银行直接写最终输出；旧银行函数体保原字段顺序。
use super::*;
pub(super) fn append(meshes: &[MeshData], output: &mut Vec<u8>) -> XorResult<()> {
    for mesh in meshes {
        for index in 0..mesh.vertices.positions.len() {
            for value in mesh.vertices.positions[index]
                .iter()
                .chain(&mesh.vertices.normals[index])
                .chain(&mesh.vertices.tangents[index])
                .chain(&mesh.vertices.uvs[index])
            {
                output.extend_from_slice(&value.to_bits().to_le_bytes());
            }
            if !mesh.vertices.uv1.is_empty() {
                for value in mesh.vertices.uv1[index] {
                    output.extend_from_slice(&value.to_bits().to_le_bytes());
                }
            }
            if let Some(skin) = &mesh.skin_binding {
                for j in skin.vertices[index].joints {
                    output.extend_from_slice(&j.to_le_bytes());
                }
                for w in skin.vertices[index].weights {
                    output.extend_from_slice(&w.to_bits().to_le_bytes());
                }
            }
        }
        // UV1紧跟每个48B旧顶点，默认目录完全不改变原bank。
        for index in &mesh.indices {
            output.extend_from_slice(&index.to_le_bytes());
        }
        if !mesh.morph_targets.is_empty() {
            super::super::morph::codec::append(
                &mesh.morph_targets,
                mesh.vertices.positions.len(),
                output,
            )?;
        }
    }
    Ok(())
}
