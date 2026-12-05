//! 规则块优先共享三角/线模板；小页追加绝对索引交给通用分页器。
mod edges;
pub(in crate::canvas_wgpu::scene) mod shared;
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{mesh::SceneMesh, visibility::lod::LodError},
};
use crate::production::RenderTerrainGridAsset;
pub(in crate::canvas_wgpu::scene) use edges::append_edges;

pub(in crate::canvas_wgpu::scene) fn append_indices(
    output: &mut SceneMesh,
    pair: &RenderTerrainGridAsset,
    vertex_base: u32,
    limit: u64,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<u32, CanvasRenderError> {
    let count = output
        .indices
        .len()
        .checked_add(pair.expanded_index_count() as usize)
        .ok_or_else(overflow)?;
    let bytes = count as u64 * 4
        + output.vertices.len() as u64
            * std::mem::size_of::<crate::canvas_wgpu::scene::mesh::SceneVertex>() as u64;
    if bytes > limit || count > u32::MAX as usize {
        return Err(overflow());
    }
    let start = output.indices.len() as u32;
    output
        .indices
        .try_reserve_exact(pair.expanded_index_count() as usize)
        .map_err(|_| overflow())?;
    for (ordinal, index) in pair.expanded_indices().enumerate() {
        if ordinal % 4096 == 0 {
            crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
        }
        output
            .indices
            .push(vertex_base.checked_add(index).ok_or_else(overflow)?);
    }
    Ok(start)
}
pub(in crate::canvas_wgpu::scene) fn append_errors(
    output: &mut SceneMesh,
    pair: &RenderTerrainGridAsset,
) -> Result<Vec<u32>, CanvasRenderError> {
    let mut starts = Vec::new();
    starts
        .try_reserve_exact(pair.patches().len())
        .map_err(|_| overflow())?;
    for patch in pair.patches() {
        starts.push(u32::try_from(output.lod.errors.len()).map_err(|_| overflow())?);
        output
            .lod
            .errors
            .try_reserve_exact(patch.choices.len())
            .map_err(|_| overflow())?;
        for error in &patch.errors {
            for _ in 0..16 {
                output.lod.errors.push(LodError {
                    value: [*error, 0.0, 0.0, 0.0],
                });
            }
        }
    }
    Ok(starts)
}
fn overflow() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneInstance {
        object_id: "__xor_terrain_geometry".into(),
        reason: "地形实际VB/IB/误差目录超过原冷额度或u32",
    }
}
