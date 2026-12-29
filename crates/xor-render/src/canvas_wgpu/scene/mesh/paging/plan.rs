//! 保原首次来源次序去重，再用同一打包器计页；不保存另一份完整几何。
use super::{super::SceneMesh, packing::GeometryPacker};
use crate::canvas_wgpu::CanvasRenderError;

#[derive(Clone, Copy)]
struct Source {
    key: [u32; 4],
    order: usize,
    contours: bool,
    wind: bool,
}
pub(super) fn build(
    mesh: &SceneMesh,
    page_bytes: u64,
    limit: u64,
    shared: &super::terrain_pages::TerrainPages,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    placement: super::routes::Placement,
) -> Result<Vec<[usize; 2]>, CanvasRenderError> {
    let invalid = || super::layout::invalid("分页来源计划数量/容量溢出");
    let generic = || {
        let base = mesh.batches.iter().map(|b| {
            (
                b.indices.start,
                &b.indices,
                &b.edge_indices,
                b.primitive.contour_mask().is_some(),
                b.opaque_wind_depth(),
            )
        });
        let levels = mesh.lod.geometry.iter().map(|g| {
            (
                mesh.batches
                    .get(g.base_batch as usize)
                    .map_or(u32::MAX, |b| b.indices.start),
                &g.indices,
                &g.edges,
                mesh.batches
                    .get(g.base_batch as usize)
                    .is_some_and(|b| b.primitive.contour_mask().is_some()),
                mesh.batches
                    .get(g.base_batch as usize)
                    .is_some_and(|b| b.opaque_wind_depth()),
            )
        });
        // 上传顺序按实际绘制的 LOD 族排列，非 LOD 项仍按原序追加，逻辑目录不变。
        let (before, after) = if placement.local {
            (Some(levels), None)
        } else {
            (None, Some(levels))
        };
        before
            .into_iter()
            .flatten()
            .chain(base)
            .chain(after.into_iter().flatten())
            .filter(|(fine, tri, edge, _, _)| shared.address(*fine, tri, edge, 0).is_none())
    };
    let count = generic().count();
    if count == 0 {
        return Ok(Vec::new());
    }
    let bytes = (count as u64)
        .checked_mul(std::mem::size_of::<Source>() as u64)
        .and_then(|n| n.checked_add((mesh.vertices.len() as u64).checked_mul(12)?))
        .ok_or_else(invalid)?;
    if bytes > limit {
        return Err(super::layout::capacity("分页来源计划", bytes, limit));
    }
    let mut sources = Vec::new();
    sources.try_reserve_exact(count).map_err(|_| invalid())?;
    let source_bytes = sources.capacity() as u64 * std::mem::size_of::<Source>() as u64;
    if source_bytes
        .checked_add(mesh.vertices.len() as u64 * 12)
        .is_none_or(|n| n > limit)
    {
        return Err(invalid());
    }
    for (order, (_, tri, edge, contours, wind)) in generic().enumerate() {
        sources.push(Source {
            key: [tri.start, tri.end, edge.start, edge.end],
            order,
            contours,
            wind,
        });
    }
    // 排序只去除同原cache的相同range；复排order保持首次遇见的原页布局。
    sources.sort_unstable_by_key(|s| (s.key, s.order));
    if sources
        .windows(2)
        .any(|p| p[0].key == p[1].key && p[0].contours != p[1].contours)
    {
        return Err(invalid());
    }
    sources.dedup_by_key(|s| s.key);
    sources.sort_unstable_by_key(|s| s.order);
    let mut planner = GeometryPacker::planner(
        &mesh.vertices,
        &mesh.indices,
        page_bytes,
        limit,
        !mesh.skinning.actors.is_empty(),
        source_bytes,
    )?
    .with_cancel(cancel);
    planner.stream_pages = placement.stream;
    planner.group_wind = placement.local;
    for source in &sources {
        let [ts, te, es, ee] = source.key;
        planner.geometry_with_contours(ts..te, es..ee, source.contours, source.wind)?;
    }
    let pages = planner.finish_plan(count != 0)?;
    #[cfg(test)]
    eprintln!(
        "分页计划目录：original_ranges={count} unique_ranges={} source_plan_capacity_bytes={source_bytes} page_plan_capacity_bytes={} source_scratch_logical_bytes={}；源几何不复制到计划",
        sources.len(),
        pages.capacity() * std::mem::size_of::<[usize; 2]>(),
        mesh.vertices.len() * 12
    );
    Ok(pages)
}
