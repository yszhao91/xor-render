//! 离源包先借原bank验证真实fine内容；不分配第二份VB/IB或大高度Arc。
use super::{mesh, validation::error, TerrainGridSettings};
use crate::production::RenderMeshVertex;
use xor_base::XorResult;
pub(in crate::production) fn validate_vertex_bytes(
    source: &xor_asset::HeightfieldProbe<'_>,
    size: [f32; 3],
    bytes: &[u8],
) -> XorResult<()> {
    if bytes.len() as u64 != u64::from(source.width) * u64::from(source.height) * 48 {
        return Err(error("地形fine顶点数量不匹配"));
    }
    for (i, b) in bytes.as_chunks::<48>().0.iter().enumerate() {
        let v = mesh::generated_vertex(
            source.width,
            source.height,
            |x, z| {
                let offset = ((z * source.width + x) * 4) as usize;
                f32::from_bits(u32::from_le_bytes(
                    source.heights_le[offset..offset + 4].try_into().unwrap(),
                ))
            },
            size,
            i as u32 % source.width,
            i as u32 / source.width,
        )?;
        let expected = vertex_words(&v);
        if expected
            .into_iter()
            .zip(b.as_chunks::<4>().0)
            .any(|(v, b)| v != u32::from_le_bytes(*b))
        {
            return Err(error("地形fine顶点与真实高度源不一致"));
        }
    }
    Ok(())
}
pub(in crate::production) fn validate_triangle_bytes(
    width: u32,
    height: u32,
    settings: TerrainGridSettings,
    bytes: &[u8],
) -> XorResult<()> {
    let c = settings.chunk_cells;
    if bytes.len() as u64 != u64::from(width - 1) * u64::from(height - 1) * 24 {
        return Err(error("地形fine三角数量不匹配"));
    }
    let mut words = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b));
    for z in (0..height - 1).step_by(c as usize) {
        for x in (0..width - 1).step_by(c as usize) {
            for dz in 0..c {
                for dx in 0..c {
                    let a = (z + dz) * width + x + dx;
                    let b = a + 1;
                    let d = a + width;
                    for expected in [a, d, b, b, d, d + 1] {
                        if words.next() != Some(expected) {
                            return Err(error("地形fine三角拓扑与来源失配"));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
pub(in crate::production) fn validate_edge_bytes(
    width: u32,
    origin: [u32; 2],
    cells: u32,
    bytes: &[u8],
) -> XorResult<()> {
    if bytes.len() as u64 != u64::from(cells) * u64::from(cells + 1) * 16 {
        return Err(error("地形精确边数量失配"));
    }
    let mut words = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b));
    for dz in 0..=cells {
        for dx in 0..cells {
            let a = (origin[1] + dz) * width + origin[0] + dx;
            for v in [a, a + 1] {
                if words.next() != Some(v) {
                    return Err(error("地形精确水平边失配"));
                }
            }
        }
    }
    for dz in 0..cells {
        for dx in 0..=cells {
            let a = (origin[1] + dz) * width + origin[0] + dx;
            for v in [a, a + width] {
                if words.next() != Some(v) {
                    return Err(error("地形精确垂直边失配"));
                }
            }
        }
    }
    Ok(())
}
fn vertex_words(v: &RenderMeshVertex) -> [u32; 12] {
    [
        v.position[0],
        v.position[1],
        v.position[2],
        v.normal[0],
        v.normal[1],
        v.normal[2],
        v.uv[0],
        v.uv[1],
        v.tangent[0],
        v.tangent[1],
        v.tangent[2],
        v.tangent[3],
    ]
    .map(f32::to_bits)
}
