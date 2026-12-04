//! 完整源共享坐标/法线；patch边界不以局部梯度重算，不补零高度。
use super::validation::{error, reserve};
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
use xor_asset::HeightfieldPayload;
use xor_base::XorResult;

pub(super) fn build(
    source: &HeightfieldPayload,
    size: [f32; 3],
    cells: u32,
    key: String,
    revision: u64,
    limit: u64,
) -> XorResult<RenderMeshAsset> {
    let w = source.width();
    let h = source.height();
    let count = u64::from(w)
        .checked_mul(h.into())
        .ok_or_else(|| error("地形顶点计数溢出"))?;
    let indices = u64::from(w - 1)
        .checked_mul((h - 1).into())
        .and_then(|n| n.checked_mul(6))
        .ok_or_else(|| error("地形fine索引溢出"))?;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut submeshes = Vec::new();
    reserve(&mut vertices, count, limit)?;
    reserve(&mut triangles, indices, limit)?;
    let patches = u64::from((w - 1) / cells) * u64::from((h - 1) / cells);
    reserve(&mut submeshes, patches, limit)?;
    for z in 0..h {
        for x in 0..w {
            vertices.push(vertex(source, size, x, z)?);
        }
    }
    for z in (0..h - 1).step_by(cells as usize) {
        for x in (0..w - 1).step_by(cells as usize) {
            let first = u32::try_from(triangles.len()).map_err(|_| error("地形IB地址超过u32"))?;
            for dz in 0..cells {
                for dx in 0..cells {
                    let a = (z + dz) * w + x + dx;
                    let b = a + 1;
                    let c = a + w;
                    let d = c + 1;
                    triangles.extend([a, c, b, b, c, d]);
                }
            }
            // 原精确CAD grid边包含全部水平/垂直源边，刻意不生成LOD接缝假工具线。
            let mut edges = Vec::new();
            reserve(
                &mut edges,
                u64::from(cells + 1) * u64::from(cells) * 4,
                limit,
            )?;
            for dz in 0..=cells {
                for dx in 0..cells {
                    let a = (z + dz) * w + x + dx;
                    edges.extend([a, a + 1]);
                }
            }
            for dz in 0..cells {
                for dx in 0..=cells {
                    let a = (z + dz) * w + x + dx;
                    edges.extend([a, a + w]);
                }
            }
            submeshes.push(RenderSubmesh {
                primitive: Default::default(),
                edge_indices: Some(edges.into()),
                index_start: first,
                index_count: cells * cells * 6,
                material_slot: 0,
                uv1_available: false,
                tangent_tex_coord: 0,
                volume_transform: None,
                default_material: None,
            });
        }
    }
    Ok(RenderMeshAsset {
        key,
        revision,
        vertices: vertices.into(),
        indices: triangles.into(),
        uv1: None,
        submeshes,
        animation: None,
    })
}
pub(super) fn vertex(
    source: &HeightfieldPayload,
    size: [f32; 3],
    x: u32,
    z: u32,
) -> XorResult<RenderMeshVertex> {
    generated_vertex(
        source.width(),
        source.height(),
        |x, z| source.heights()[(z * source.width() + x) as usize],
        size,
        x,
        z,
    )
}
pub(super) fn generated_vertex(
    w: u32,
    h: u32,
    height: impl Fn(u32, u32) -> f32,
    size: [f32; 3],
    x: u32,
    z: u32,
) -> XorResult<RenderMeshVertex> {
    let v = xor_asset::generated_heightfield_grid_vertex(w, h, height, size, x, z)?;
    Ok(RenderMeshVertex {
        position: v.position,
        normal: v.normal,
        uv: v.uv,
        tangent: v.tangent,
    })
}
pub(super) fn digest(mesh: &RenderMeshAsset) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    for v in mesh.vertices.iter() {
        for value in v
            .position
            .iter()
            .chain(&v.normal)
            .chain(&v.uv)
            .chain(&v.tangent)
        {
            hash.update(value.to_bits().to_le_bytes());
        }
    }
    for index in mesh.indices.iter() {
        hash.update(index.to_le_bytes());
    }
    for submesh in &mesh.submeshes {
        for word in [
            submesh.index_start,
            submesh.index_count,
            submesh.material_slot,
            submesh.tangent_tex_coord,
        ] {
            hash.update(word.to_le_bytes());
        }
        hash.update([u8::from(submesh.uv1_available)]);
        if let Some(edges) = &submesh.edge_indices {
            hash.update((edges.len() as u64).to_le_bytes());
            for edge in edges.iter() {
                hash.update(edge.to_le_bytes());
            }
        }
    }
    hash.finalize().into()
}
