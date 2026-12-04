//! 将同一物理页上的地形选择留作静态几何地址，逐视图只为每个来源提交一个绘制槽。
#[cfg(test)]
mod tests;

use super::super::SceneLodPayload;
use super::layout::{capacity, invalid};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::visibility::lod::{LodBinInput, TERRAIN_CHOICE_BIT},
};

pub(super) fn compact_terrain_bins(
    lod: &SceneLodPayload,
    bins: &mut Vec<LodBinInput>,
    base_vertices: &[i32],
    limit: u64,
) -> Result<Vec<[u32; 8]>, CanvasRenderError> {
    if !base_vertices.is_empty() && base_vertices.len() != bins.len() {
        return Err(invalid("地形页内顶点偏移与物理绘制目录不一致"));
    }
    let groups = || bins.chunk_by(|left, right| left.base_batch == right.base_batch);
    let compactable = |group: &[LodBinInput]| {
        let first = &group[0];
        lod.sources
            .get(first.sources.start as usize)
            .is_some_and(|s| {
                s.levels[3] == 1
                    && s.levels[1] as usize == group.len()
                    && group.iter().enumerate().all(|(i, b)| {
                        b.level as usize == i
                            && b.geometry.page == first.geometry.page
                            && b.sources == first.sources
                    })
            })
    };
    let mut rows = 0usize;
    let mut slots = 0usize;
    for group in groups() {
        let count = if compactable(group) {
            rows = rows
                .checked_add(group.len())
                .ok_or_else(|| invalid("地形选择目录溢出"))?;
            group[0].sources.len()
        } else {
            group.len()
        };
        slots = slots
            .checked_add(count)
            .ok_or_else(|| invalid("地形绘制目录溢出"))?;
    }
    if rows == 0 {
        if base_vertices.iter().any(|&v| v != 0) {
            return Err(invalid("多页地形片段缺少可消费的顶点偏移"));
        }
        return Ok(Vec::new());
    }
    let bytes = (rows as u64)
        .saturating_mul(32)
        .saturating_add((slots as u64).saturating_mul(std::mem::size_of::<LodBinInput>() as u64));
    if bytes > limit || rows >= TERRAIN_CHOICE_BIT as usize {
        return Err(capacity("地形单来源绘制目录", bytes, limit));
    }
    let mut choices = Vec::new();
    let mut compact = Vec::new();
    choices
        .try_reserve_exact(rows)
        .map_err(|_| invalid("地形选择目录分配失败"))?;
    compact
        .try_reserve_exact(slots)
        .map_err(|_| invalid("地形绘制目录分配失败"))?;
    let mut position = 0;
    for group in groups() {
        if compactable(group) {
            let offset = choices.len() as u32;
            let mut geometry = group[0].geometry.clone();
            for (i, bin) in group.iter().enumerate() {
                let address = &bin.geometry;
                if geometry.triangles.is_empty() {
                    geometry.triangles = address.triangles.clone();
                }
                if geometry.edges.is_empty() {
                    geometry.edges = address.edges.clone();
                }
                choices.push([
                    address.triangles.start,
                    address.triangles.len() as u32,
                    address.edges.start,
                    address.edges.len() as u32,
                    base_vertices.get(position + i).copied().unwrap_or(0) as u32,
                    0,
                    0,
                    0,
                ]);
            }
            // 同批实例共享选择表，但不同视口/实例的屏幕误差及接缝可能不同。
            for source in group[0].sources.clone() {
                compact.push(LodBinInput {
                    base_batch: group[0].base_batch,
                    sources: source..source + 1,
                    level: TERRAIN_CHOICE_BIT | offset,
                    geometry: geometry.clone(),
                });
            }
        } else {
            if !base_vertices.is_empty()
                && base_vertices[position..position + group.len()]
                    .iter()
                    .any(|&v| v != 0)
            {
                return Err(invalid("多页地形片段缺少可消费的顶点偏移"));
            }
            compact.extend_from_slice(group);
        }
        position += group.len();
    }
    *bins = compact;
    Ok(choices)
}
