//! 所有patch/16边模板一次冷构建；不进入逐帧路径。
use super::{
    errors, templates,
    validation::{error, joint, reserve},
    TerrainGeometryChoice, TerrainGridSettings, TerrainPatch,
};
use crate::production::RenderMeshAsset;
use xor_asset::HeightfieldPayload;
use xor_base::XorResult;
pub(super) fn compile(
    source: &HeightfieldPayload,
    mesh: &RenderMeshAsset,
    settings: TerrainGridSettings,
    limit: u64,
) -> XorResult<(Vec<TerrainPatch>, Vec<u32>, u32, u64)> {
    let c = settings.chunk_cells;
    let cols = (source.width() - 1) / c;
    let rows = (source.height() - 1) / c;
    let count = cols
        .checked_mul(rows)
        .ok_or_else(|| error("地形patch计数溢出"))?;
    let max = settings.maximum_level();
    let mut patches = Vec::new();
    reserve(&mut patches, count.into(), limit)?;
    let templates = templates::build(source.width(), count, settings, limit)?;
    let words =
        u32::try_from(templates.indices.len()).map_err(|_| error("地形共享模板地址超过 u32"))?;
    let fine = mesh.vertices.len() as u64 * 48
        + mesh.indices.len() as u64 * 4
        + mesh.submeshes.capacity() as u64
            * std::mem::size_of::<crate::production::RenderSubmesh>() as u64
        + mesh
            .submeshes
            .iter()
            .filter_map(|s| s.edge_indices.as_ref())
            .map(|e| e.len() as u64 * 4)
            .sum::<u64>();
    joint(
        [
            fine,
            source.logical_bytes(),
            templates.indices.capacity() as u64 * 4,
            templates.ranges.capacity() as u64 * std::mem::size_of::<std::ops::Range<u32>>() as u64,
            count as u64 * std::mem::size_of::<TerrainPatch>() as u64,
        ],
        limit,
    )?;
    for pz in 0..rows {
        for px in 0..cols {
            let origin = [px * c, pz * c];
            let id = pz * cols + px;
            let neighbors = [
                if pz > 0 { id - cols } else { u32::MAX },
                if px + 1 < cols { id + 1 } else { u32::MAX },
                if pz + 1 < rows { id + cols } else { u32::MAX },
                if px > 0 { id - 1 } else { u32::MAX },
            ];
            let mut minimum = [f32::INFINITY; 3];
            let mut maximum = [f32::NEG_INFINITY; 3];
            for z in origin[1]..=origin[1] + c {
                for x in origin[0]..=origin[0] + c {
                    let v = &mesh.vertices[(z * source.width() + x) as usize];
                    for axis in 0..3 {
                        minimum[axis] = minimum[axis].min(v.position[axis]);
                        maximum[axis] = maximum[axis].max(v.position[axis]);
                    }
                }
            }
            let mut choices = Vec::new();
            let mut errors = Vec::new();
            reserve(&mut choices, u64::from(max + 1) * 16, limit)?;
            reserve(&mut errors, u64::from(max + 1), limit)?;
            let slot = &mesh.submeshes[id as usize];
            for mask in 0..16 {
                choices.push(TerrainGeometryChoice {
                    choice: mask,
                    indices: slot.index_start..slot.index_start + slot.index_count,
                });
            }
            errors.push(0.0);
            let mut previous = 0.0_f32;
            for level in 1..=max {
                let bound = previous.max(errors::level_vertical_bound(
                    &mesh.vertices,
                    source.width(),
                    origin,
                    c,
                    level,
                ));
                for mask in 0..16 {
                    // 保持原patch/level/mask完整展开地址；相对bank仅存一次。
                    let range = &templates.ranges[((level - 1) * 16 + mask) as usize];
                    let base = id
                        .checked_mul(words)
                        .ok_or_else(|| error("地形虚拟展开地址溢出"))?;
                    let first = base
                        .checked_add(range.start)
                        .ok_or_else(|| error("地形虚拟展开地址溢出"))?;
                    let end = base
                        .checked_add(range.end)
                        .ok_or_else(|| error("地形虚拟展开地址溢出"))?;
                    choices.push(TerrainGeometryChoice {
                        choice: level * 16 + mask,
                        indices: first..end,
                    });
                }
                errors.push(bound);
                previous = bound;
            }
            patches.push(TerrainPatch {
                origin,
                neighbors,
                minimum,
                maximum,
                errors,
                choices,
            });
        }
    }
    let work = joint(
        [
            fine,
            source.logical_bytes(),
            templates.indices.capacity() as u64 * 4,
            patches.capacity() as u64 * std::mem::size_of::<TerrainPatch>() as u64,
            patches
                .iter()
                .map(|p| {
                    p.choices.capacity() as u64
                        * std::mem::size_of::<TerrainGeometryChoice>() as u64
                        + p.errors.capacity() as u64 * 4
                })
                .sum(),
        ],
        limit,
    )?;
    Ok((patches, templates.indices, templates.expanded_count, work))
}
