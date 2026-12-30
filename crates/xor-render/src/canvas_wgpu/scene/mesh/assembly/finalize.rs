//! 原批次冷缓存与物理页打包；从builder纯拆分，数值/顺序保持。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
pub(super) fn finish(
    output: &mut SceneMesh,
    scene: &CanvasSceneSnapshot,
    assets: SceneMeshAssetView<'_>,
    stream_pages: bool,
) -> Result<(), CanvasRenderError> {
    output.reference_meshes =
        crate::canvas_wgpu::scene::reference_meshes::ReferenceMeshes::prepare_for_mesh(
            scene, &assets, output,
        )?;
    output.transparent = super::super::transparent::directory(output);
    output.glass = super::super::transparent::glass_directory(output);
    output.glass_demand =
        crate::canvas_wgpu::scene::pipeline::glass::GlassDemand::from_batches(&output.batches);
    output.has_authored_lines = output.batches.iter().any(|b| {
        b.primitive.is_authored_line()
            && b.draw_domain != super::super::SceneDrawDomain::VisualFeedback
    });
    output.has_opaque_surfaces = output.batches.iter().any(|batch| {
        batch.draw_domain != super::super::SceneDrawDomain::VisualFeedback
            && !batch.indices.is_empty()
            && batch.material.surface.alpha_mode != crate::production::RenderAlphaMode::Blend
    });
    output.has_coated_surfaces = output
        .batches
        .iter()
        .any(|b| b.material_key.coated() && !b.material_key.specular_textured());
    output.has_coated_blend = output.batches.iter().any(|b| {
        b.material_key.coated()
            && !b.material_key.specular_textured()
            && b.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend
    });
    for batch in &output.batches {
        if !batch.material_key.specular_textured() {
            continue;
        }
        let blend = batch.material.surface.alpha_mode == crate::production::RenderAlphaMode::Blend;
        if batch.material_key.coated() {
            output.specular_demand.coated = true;
            output.specular_demand.coated_blend |= blend;
        } else {
            output.specular_demand.base = true;
            output.specular_demand.base_blend |= blend;
        }
    }
    output.has_always_shaded = output.batches.iter().any(|batch| batch.always_shaded);
    // 源顶点已齐备，分页可能释放原始顶点。动态几何和共享地形不作此承诺。
    output.white_vertices = !output.vertices.is_empty()
        && output.skinning.actors.is_empty()
        && output.dynamic_draw_bounds.is_empty()
        && output.terrain_grids.is_empty()
        && output.gizmo_instances.is_empty()
        && output.instance_objects.iter().all(Option::is_some)
        && output.vertices.iter().all(|v| v.color[..3] == [1.0; 3]);
    output.main_layer_demands = [
        crate::canvas_wgpu::scene::pipeline::MainLayerDemand::cold(
            output,
            crate::canvas::RenderCanvasProfile::Scene3D,
        ),
        crate::canvas_wgpu::scene::pipeline::MainLayerDemand::cold(
            output,
            crate::canvas::RenderCanvasProfile::Game,
        ),
    ];
    let page_limit = if let Some(limit) = assets.joint_cpu_limit {
        page_allowance(output, limit)?
    } else {
        assets.geometry_prepare_limit_bytes
    };
    super::super::paging::pack_with_limit_cancellable(
        output,
        assets.geometry_page_bytes.min(assets.max_buffer_size),
        page_limit,
        assets.cancel,
        stream_pages,
    )?;
    output.material_graph_mask_sources =
        crate::canvas_wgpu::scene::material_graph_plan::mask_sources(&output.batches);
    Ok(())
}

/// 冷装配已经追加完全部模型、LOD 和工具几何，之后只读或原槽更新。
/// 在物理页规划前归还增长时的空槽，避免上一代和下一代同时持有两套空尾。
fn page_allowance(mesh: &mut SceneMesh, limit: u64) -> Result<u64, CanvasRenderError> {
    use crate::canvas_wgpu::scene::cpu_preparation::mesh_capacity_bytes;
    let before = mesh_capacity_bytes(mesh);
    let mut free = limit.saturating_sub(before);
    // 先归还通常较小的索引尾，腾出顶点搬迁的空间。第一次没放下的索引可重试。
    if before <= limit {
        let done = compact(&mut mesh.indices, &mut free);
        let after_indices = free;
        compact(&mut mesh.vertices, &mut free);
        if !done && free > after_indices {
            compact(&mut mesh.indices, &mut free);
        }
    }
    let logical = mesh_capacity_bytes(mesh);
    if cfg!(debug_assertions) && std::env::var("XOR_GPU_FRAME_TIMING").as_deref() == Ok("1") {
        eprintln!(
            "[ScenePaging] allowance_bytes={limit} logical_before={before} logical_after={logical}"
        );
    }
    limit
        .checked_sub(logical)
        .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "SceneCPU逻辑/物理联合容量",
            required_bytes: logical,
            max_bytes: limit,
        })
}

/// 只在联合额度可容纳新旧数组的瞬时峰值时搬迁。分配失败保留原数组并按原容量准入。
fn compact<T>(rows: &mut Vec<T>, free: &mut u64) -> bool {
    let stride = size_of::<T>() as u64;
    if rows.capacity() == rows.len() || stride == 0 {
        return true;
    }
    let mut exact = Vec::new();
    if (rows.len() as u64) * stride > *free
        || exact.try_reserve_exact(rows.len()).is_err()
        || exact.capacity() >= rows.capacity()
        || (exact.capacity() as u64) * stride > *free
    {
        return false;
    }
    let released = (rows.capacity() - exact.capacity()) as u64 * stride;
    exact.append(rows);
    *rows = exact;
    *free += released;
    true
}

#[cfg(test)]
#[test]
fn cold_logical_tail_is_reclaimed_only_when_both_copies_fit() {
    let mut rows = Vec::with_capacity(100);
    rows.extend([5u32, 7, 2]);
    let old = rows.capacity();
    let mut free = 11;
    assert!(!compact(&mut rows, &mut free));
    assert_eq!((free, rows.capacity()), (11, old));
    free = 12;
    assert!(compact(&mut rows, &mut free));
    assert_eq!(rows, [5, 7, 2]);
    assert_eq!((rows.capacity(), free), (3, 4 * old as u64));
    assert!(compact(&mut rows, &mut free));
    assert_eq!(free, 4 * old as u64);
}

#[cfg(test)]
#[test]
fn page_allowance_preserves_joint_charge_and_original_order() {
    use crate::canvas_wgpu::scene::cpu_preparation::mesh_capacity_bytes;
    let mut m = SceneMesh::default();
    m.indices.reserve_exact(128);
    m.indices.extend([1, 2, 0]);
    m.vertices.reserve_exact(32);
    m.vertices.resize(3, bytemuck::Zeroable::zeroed());
    let before = mesh_capacity_bytes(&m);
    assert!(page_allowance(&mut m, before - 1).is_err());
    let limit = before + 12;
    let remaining = page_allowance(&mut m, limit).unwrap();
    assert!(remaining > 12);
    assert_eq!(m.vertices.capacity(), 3);
    assert_eq!(m.indices, [1, 2, 0]);
    assert_eq!(remaining + mesh_capacity_bytes(&m), limit);
}
