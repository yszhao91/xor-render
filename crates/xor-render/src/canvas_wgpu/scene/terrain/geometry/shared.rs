//! 规则网格的三角及边模板用块内行距存一份。原网格的细层保留作者索引。
use super::overflow;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        cpu_preparation::checkpoint,
        mesh::{SceneMesh, SceneVertex, unique_edges_bounded},
    },
};
use crate::production::RenderTerrainGridAsset;
use std::{ops::Range, sync::atomic::AtomicBool};

pub(in crate::canvas_wgpu::scene) struct SharedTerrainPatch {
    pub(in crate::canvas_wgpu::scene) origin: u32,
    pub(in crate::canvas_wgpu::scene) triangles: Range<u32>,
    pub(in crate::canvas_wgpu::scene) edges: Range<u32>,
}
/// 同资产所有块的细层范围以及唯一的粗层模板银行。
pub(in crate::canvas_wgpu::scene) struct SharedTerrainGrid {
    pub(in crate::canvas_wgpu::scene) width: u32,
    pub(in crate::canvas_wgpu::scene) side: u32,
    pub(in crate::canvas_wgpu::scene) bank: Range<u32>,
    pub(in crate::canvas_wgpu::scene) patches: Vec<SharedTerrainPatch>,
}
/// 单页可同时放下整块及全部接缝时走共享布局；设备的小页仍逐完整图元切分。
pub(in crate::canvas_wgpu::scene) fn fits(
    pair: &RenderTerrainGridAsset,
    fine_words: usize,
    page_bytes: u64,
) -> bool {
    let side = u64::from(pair.settings().chunk_cells + 1);
    let index_limit = (page_bytes / 4).min(u64::from(u32::MAX));
    let vertex_limit = (page_bytes / size_of::<SceneVertex>() as u64).min(i32::MAX as u64);
    // 每个三角最多生成三条独立边；保守的上界避免先分配再回退。
    (pair.coarse_templates().len() as u64 * 3 + fine_words as u64) <= index_limit
        && side * side <= vertex_limit
}

/// 两种行距间按网格坐标转换；拒绝跨过本块边界的来源，避免索引串到相邻块。
pub(in crate::canvas_wgpu::scene) fn local(
    index: u32,
    width: u32,
    side: u32,
) -> Result<u32, CanvasRenderError> {
    let x = index % width;
    let z = index / width;
    if x >= side || z >= side {
        return Err(overflow());
    }
    Ok(z * side + x)
}

pub(in crate::canvas_wgpu::scene) fn append_bank(
    output: &mut SceneMesh,
    pair: &RenderTerrainGridAsset,
    limit: u64,
    cancel: Option<&AtomicBool>,
) -> Result<(Range<u32>, Vec<Range<u32>>), CanvasRenderError> {
    let first = pair.patches().first().ok_or_else(overflow)?;
    let width = pair.source().width();
    let side = pair.settings().chunk_cells + 1;
    let triangles = pair.coarse_templates();
    let first_index = u32::try_from(output.indices.len()).map_err(|_| overflow())?;
    let vertex_bytes = size_of::<SceneVertex>() as u64 * output.vertices.capacity() as u64;
    let choices = &first.choices[16..];
    let directory = size_of::<Range<u32>>() as u64 * choices.len() as u64;
    let fixed = vertex_bytes.checked_add(directory).ok_or_else(overflow)?;
    let max_words = triangles.len().checked_mul(3).ok_or_else(overflow)?;
    let end = output
        .indices
        .len()
        .checked_add(max_words)
        .ok_or_else(overflow)?;
    if end > u32::MAX as usize || fixed.checked_add(end as u64 * 4).is_none_or(|n| n > limit) {
        return Err(overflow());
    }
    output
        .indices
        .try_reserve_exact(max_words)
        .map_err(|_| overflow())?;
    let remaining = limit
        .checked_sub(fixed + output.indices.capacity() as u64 * 4)
        .ok_or_else(overflow)?;
    for chunk in triangles.chunks(4096) {
        checkpoint(cancel)?;
        for &i in chunk {
            output.indices.push(local(i, width, side)?);
        }
    }
    let mut ranges = Vec::new();
    ranges
        .try_reserve_exact(choices.len())
        .map_err(|_| overflow())?;
    for choice in choices {
        checkpoint(cancel)?;
        let start = first_index as usize + choice.indices.start as usize;
        let end = first_index as usize + choice.indices.end as usize;
        let edges = unique_edges_bounded(
            output.indices.get(start..end).ok_or_else(overflow)?,
            remaining,
        )?;
        let start = output.indices.len() as u32;
        output.indices.extend_from_slice(&edges);
        ranges.push(start..output.indices.len() as u32);
    }
    Ok((first_index..output.indices.len() as u32, ranges))
}
