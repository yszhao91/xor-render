//! 同primitive/profile的CPU候选与当前retained共用原几何上限，不加第二额度。
use super::super::mesh::{PrimitiveMeshes, SceneMesh};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    CanvasRenderError,
};
pub(super) fn error(e: ResourceBudgetError) -> CanvasRenderError {
    let (required, max) = match e {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => (required_bytes, limit_bytes),
        _ => (u64::MAX, 0),
    };
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "SceneCPU当前/候选联合容量",
        required_bytes: required,
        max_bytes: max,
    }
}
pub(super) fn initial(
    limit: u64,
    primitives: &PrimitiveMeshes,
) -> Result<(ResourceBudget, ResourceLease), CanvasRenderError> {
    let (account, empty) = ResourceBudget::with_initial(limit, 0);
    drop(empty);
    let mut reservation = account
        .reserve(primitives.capacity_bytes() + std::mem::size_of::<super::profile::Owner>() as u64)
        .map_err(error)?;
    let lease = reservation
        .lease(reservation.remaining_bytes())
        .map_err(error)?;
    Ok((account, lease))
}
pub(in crate::canvas_wgpu::scene) fn mesh_bytes(mesh: &SceneMesh) -> u64 {
    let mut total = std::mem::size_of::<SceneMesh>() as u64;
    total = total.saturating_add(mesh.reference_meshes.capacity_bytes());
    // 用类型推导计算容量，空但已分配的Vec同样收费。
    fn bytes<T>(v: &Vec<T>) -> u64 {
        v.capacity() as u64 * std::mem::size_of::<T>() as u64
    }
    macro_rules! vecs {($($v:expr),*)=>{$(total=total.saturating_add(bytes($v));)*};}
    vecs!(
        &mesh.vertices,
        &mesh.terrain_grids,
        &mesh.indices,
        &mesh.instances,
        &mesh.batches,
        &mesh.page_extents,
        &mesh.base_bins,
        &mesh.base_fragments,
        &mesh.instance_materials,
        &mesh.material_parameters,
        &mesh.material_programs,
        &mesh.instance_objects,
        &mesh.gizmo_instances,
        &mesh.transparent,
        &mesh.glass,
        &mesh.edge_batches,
        &mesh.wind_recipes,
        &mesh.lod.sources,
        &mesh.lod.errors,
        &mesh.lod.geometry,
        &mesh.lod.terrain_choices,
        &mesh.lod.bins
    );
    for grid in &mesh.terrain_grids {
        vecs!(&grid.patches);
    }
    if let Some(programs) = &mesh.author_programs {
        total = total.saturating_add(programs.capacity_bytes());
    }
    total = total
        .saturating_add(mesh.geometry_page_cpu_capacity_bytes)
        .saturating_add(std::mem::size_of_val(mesh.terrain.rows.as_ref()) as u64);
    for key in mesh.instance_objects.iter().flatten() {
        total = total.saturating_add(key.capacity() as u64);
    }
    for (_, key) in &mesh.gizmo_instances {
        total = total.saturating_add(key.capacity() as u64);
    }
    for batch in &mesh.batches {
        total = total.saturating_add(
            (batch.material.key.capacity() + batch.material.label.capacity()) as u64,
        );
        for key in batch.material.textures.texture_keys() {
            total = total.saturating_add(key.len() as u64 * 2);
        }
    }
    for group in &mesh.hlod.groups {
        vecs!(&group.sources, &group.children);
    }
    for route in [&mesh.indirect_runs.visible, &mesh.indirect_runs.lod] {
        vecs!(&route.surface, &route.wireframe_surface, &route.edges);
    }
    vecs!(&mesh.indirect_runs.shadows);
    total
}
