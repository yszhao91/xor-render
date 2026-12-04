//! 只派生80份相对coarse边模板，再按原patch来源展开；临时计划不形成另一资产bank。
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        mesh::{SceneMesh, unique_edges_bounded},
        terrain::geometry::overflow,
    },
};
use crate::production::RenderTerrainGridAsset;
use std::ops::Range;

pub(in crate::canvas_wgpu::scene) fn append_edges(
    output: &mut SceneMesh,
    pair: &RenderTerrainGridAsset,
    vertex_base: u32,
    limit: u64,
) -> Result<Vec<Range<u32>>, CanvasRenderError> {
    let first = pair.patches().first().ok_or_else(overflow)?;
    let count = first.choices.len().checked_sub(16).ok_or_else(overflow)?;
    let initial = output.vertices.capacity() as u64
        * std::mem::size_of::<crate::canvas_wgpu::scene::mesh::SceneVertex>() as u64
        + output.indices.capacity() as u64 * 4;
    let mut templates: Vec<Vec<u32>> = Vec::new();
    templates.try_reserve_exact(count).map_err(|_| overflow())?;
    let mut live = initial
        .checked_add(templates.capacity() as u64 * std::mem::size_of::<Vec<u32>>() as u64)
        .ok_or_else(overflow)?;
    for choice in &first.choices[16..] {
        let triangle = pair
            .coarse_templates()
            .get(choice.indices.start as usize..choice.indices.end as usize)
            .ok_or_else(overflow)?;
        let edges = unique_edges_bounded(triangle, limit.checked_sub(live).ok_or_else(overflow)?)?;
        live = live
            .checked_add(edges.capacity() as u64 * 4)
            .ok_or_else(overflow)?;
        templates.push(edges);
    }
    let patches = pair.patches().len();
    let range_count = patches.checked_mul(count).ok_or_else(overflow)?;
    let range_bytes = (range_count as u64)
        .checked_mul(std::mem::size_of::<Range<u32>>() as u64)
        .ok_or_else(overflow)?;
    if live.checked_add(range_bytes).is_none_or(|n| n > limit) {
        return Err(overflow());
    }
    let mut ranges = Vec::new();
    ranges
        .try_reserve_exact(range_count)
        .map_err(|_| overflow())?;
    live = live
        .checked_add(ranges.capacity() as u64 * std::mem::size_of::<Range<u32>>() as u64)
        .ok_or_else(overflow)?;
    let words = templates
        .iter()
        .try_fold(0_usize, |n, t| n.checked_add(t.len()))
        .and_then(|n| n.checked_mul(patches))
        .ok_or_else(overflow)?;
    let future = output
        .indices
        .len()
        .checked_add(words)
        .ok_or_else(overflow)?;
    if future > u32::MAX as usize || live.checked_add(words as u64 * 4).is_none_or(|n| n > limit) {
        return Err(overflow());
    }
    // 只reserve一次完整已计量候选，避免追加81k片段导致source IB反复倍增。
    let old_index_capacity_bytes = output.indices.capacity() as u64 * 4;
    output
        .indices
        .try_reserve_exact(words)
        .map_err(|_| overflow())?;
    if live
        .checked_sub(old_index_capacity_bytes)
        .and_then(|n| n.checked_add(output.indices.capacity() as u64 * 4))
        .is_none_or(|n| n > limit)
    {
        return Err(overflow());
    }
    let width = pair.source().width();
    for edges in &templates {
        for patch in pair.patches() {
            let origin = patch.origin[1]
                .checked_mul(width)
                .and_then(|n| n.checked_add(patch.origin[0]))
                .and_then(|n| n.checked_add(vertex_base))
                .ok_or_else(overflow)?;
            let start = u32::try_from(output.indices.len()).map_err(|_| overflow())?;
            for &index in edges {
                output
                    .indices
                    .push(origin.checked_add(index).ok_or_else(overflow)?);
            }
            ranges.push(start..u32::try_from(output.indices.len()).map_err(|_| overflow())?);
        }
    }
    Ok(ranges)
}
