//! 一次冷装配固定所有物理目录；同全局几何范围复用地址但不复制原实例。
use super::super::SceneMesh;
use super::packing::GeometryPacker;
use super::{GeometryDrawAddress, GeometryPageExtent, ScenePhysicalBin};
use crate::canvas_wgpu::{CanvasRenderError, scene::visibility::lod::LodBinInput};
use std::collections::HashMap;
use std::ops::Range;

type GeometryKey = (u32, u32, u32, u32);

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn pack_with_limit(
    mesh: &mut SceneMesh,
    page_bytes: u64,
    prepare_limit_bytes: u64,
) -> Result<(), CanvasRenderError> {
    pack_with_limit_cancellable(mesh, page_bytes, prepare_limit_bytes, None, false)
}

/// 原两遍页计划共用取消标志，地址/费用及页绕序完全相同。
pub(in crate::canvas_wgpu::scene) fn pack_with_limit_cancellable(
    mesh: &mut SceneMesh,
    page_bytes: u64,
    prepare_limit_bytes: u64,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    stream_pages: bool,
) -> Result<(), CanvasRenderError> {
    crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
    let started = web_time::Instant::now();
    let shared =
        super::terrain_pages::TerrainPages::build(mesh, page_bytes, prepare_limit_bytes, cancel)?;
    let generic_limit = prepare_limit_bytes - shared.bytes;
    let stream_pages = stream_pages && mesh.skinning.actors.is_empty();
    let plan = super::plan::build(
        mesh,
        page_bytes,
        generic_limit,
        &shared,
        cancel,
        stream_pages,
    )?;
    let page_offset = as_u32(plan.len())?;
    as_u32(
        plan.len()
            .checked_add(shared.pages.len())
            .ok_or_else(|| super::layout::invalid("几何页数溢出"))?,
    )?;
    #[cfg(test)]
    let planning_ns = crate::canvas_wgpu::scene::elapsed_ns(started);
    #[cfg(test)]
    let packing_started = web_time::Instant::now();
    let mut packer = GeometryPacker::exact(
        if plan.is_empty() { &[] } else { &mesh.vertices },
        &mesh.indices,
        page_bytes,
        generic_limit,
        !mesh.skinning.actors.is_empty(),
        &plan,
        plan.capacity() as u64 * std::mem::size_of::<[usize; 2]>() as u64,
    )?
    .with_cancel(cancel);
    packer.stream_pages = stream_pages;
    let mut cache = HashMap::<GeometryKey, (bool, Vec<GeometryDrawAddress>)>::new();
    let mut base_bins = Vec::new();
    let mut base_fragments = Vec::with_capacity(mesh.batches.len());
    for (base_batch, batch) in mesh.batches.iter().enumerate() {
        let base_batch = as_u32(base_batch)?;
        let first = as_u32(base_bins.len())?;
        visit_geometry(
            &mut packer,
            &mut cache,
            &batch.indices,
            &batch.edge_indices,
            batch.primitive.contour_mask().is_some(),
            shared.address(
                batch.indices.start,
                &batch.indices,
                &batch.edge_indices,
                page_offset,
            ),
            |geometry, _| {
                base_bins.push(ScenePhysicalBin {
                    base_batch,
                    geometry,
                })
            },
        )?;
        base_fragments.push(first..as_u32(base_bins.len())?);
    }
    let mut bins = Vec::new();
    let mut base_vertices = Vec::new();
    for logical in &mesh.lod.geometry {
        let batch = mesh
            .batches
            .get(logical.base_batch as usize)
            .ok_or_else(|| super::layout::invalid("LOD几何来源批次不存在"))?;
        if logical.sources != batch.instances
            || logical.level == 0
                && (logical.indices != batch.indices || logical.edges != batch.edge_indices)
        {
            return Err(super::layout::invalid("LOD几何来源与原实例/首层不一致"));
        }
        let shared_address = shared.address(
            batch.indices.start,
            &logical.indices,
            &logical.edges,
            page_offset,
        );
        visit_geometry(
            &mut packer,
            &mut cache,
            &logical.indices,
            &logical.edges,
            batch.primitive.contour_mask().is_some(),
            shared_address,
            |geometry, base| {
                if !shared.pages.is_empty() {
                    base_vertices.push(base);
                }
                bins.push(LodBinInput {
                    base_batch: logical.base_batch,
                    level: logical.level,
                    sources: logical.sources.clone(),
                    geometry,
                });
            },
        )?;
        as_u32(bins.len())?;
    }
    drop(cache);
    let mut pages = packer.finish(!plan.is_empty())?;
    let shared_pages = shared.into_pages();
    if pages.is_empty() {
        pages = shared_pages;
    } else if !shared_pages.is_empty() {
        pages
            .try_reserve_exact(shared_pages.len())
            .map_err(|_| super::layout::invalid("混合几何页目录分配失败"))?;
        pages.extend(shared_pages);
    }
    let extents = pages
        .iter()
        .map(|page| {
            Ok(GeometryPageExtent {
                vertices: as_u32(page.vertices.len())?,
                indices: as_u32(page.indices.len())?,
            })
        })
        .collect::<Result<Vec<_>, CanvasRenderError>>()?;
    for geometry in base_bins
        .iter()
        .map(|bin| &bin.geometry)
        .chain(bins.iter().map(|bin| &bin.geometry))
    {
        super::validation::address(geometry, &extents)?;
    }

    let directory_bytes =
        pages.capacity() as u64 * std::mem::size_of::<super::GeometryCpuPage>() as u64;
    let cpu_capacity = pages.iter().try_fold(directory_bytes, |total, page| {
        let vertex_bytes = (page.vertices.capacity() as u64)
            .checked_mul(std::mem::size_of::<super::super::SceneVertex>() as u64);
        let index_bytes = (page.indices.capacity() as u64)
            .checked_mul(4)
            .and_then(|v| {
                v.checked_add(
                    page.source_vertices
                        .as_ref()
                        .map_or(0, |s| s.capacity() as u64 * 4),
                )
            });
        vertex_bytes
            .zip(index_bytes)
            .and_then(|(vertices, indices)| total.checked_add(vertices)?.checked_add(indices))
            .ok_or_else(|| super::layout::invalid("几何页CPU缓存容量溢出"))
    })?;
    let extra = mesh
        .skinning
        .cold_page_bytes(&pages, cpu_capacity, prepare_limit_bytes)?;
    let choice_limit = prepare_limit_bytes
        .saturating_sub(cpu_capacity)
        .saturating_sub(extra)
        .saturating_sub(size_of::<i32>() as u64 * base_vertices.capacity() as u64)
        .saturating_sub(size_of::<LodBinInput>() as u64 * bins.capacity() as u64);
    let terrain_choices = super::terrain_bins::compact_terrain_bins(
        &mesh.lod,
        &mut bins,
        &base_vertices,
        choice_limit,
    )?;
    // 全部描述验证通过才整体安装；失败不发布半套页/物理目录。
    std::sync::Arc::get_mut(&mut mesh.skinning)
        .expect("冷页尚未共享")
        .pack_pages(&pages)?;
    std::sync::Arc::get_mut(&mut mesh.skinning)
        .unwrap()
        .pack_batches(&mesh.batches, &mesh.indices);
    mesh.geometry_pages = pages;
    mesh.geometry_page_cpu_capacity_bytes = cpu_capacity
        .checked_add(extra)
        .ok_or_else(|| super::layout::invalid("动态冷缓存费用溢出"))?;
    mesh.page_extents = extents;
    mesh.base_bins = base_bins;
    mesh.base_fragments = base_fragments;
    mesh.lod.bins = bins;
    mesh.lod.terrain_choices = terrain_choices;
    mesh.geometry_paging_cpu_ns = crate::canvas_wgpu::scene::elapsed_ns(started);
    #[cfg(test)]
    {
        let vertex_stride = std::mem::size_of::<super::super::SceneVertex>() as u64;
        let packed_vertices = mesh
            .geometry_pages
            .iter()
            .map(|p| p.vertices.len() as u64)
            .sum::<u64>();
        let packed_indices = mesh
            .geometry_pages
            .iter()
            .map(|p| p.indices.len() as u64)
            .sum::<u64>();
        let packed_source_maps = mesh
            .geometry_pages
            .iter()
            .map(|p| p.source_vertices.as_ref().map_or(0, |s| s.len() as u64))
            .sum::<u64>();
        eprintln!(
            "精确两遍分页CPU：planning_ns={planning_ns} packing_ns={} total_ns={} source_v_len={} source_v_cap={} source_i_len={} source_i_cap={} source_bytes={} packed_v_len={packed_vertices} packed_i_len={packed_indices} packed_map_len={packed_source_maps} packed_buffer_logical_bytes={} packed_capacity={} page_descriptor_bytes={directory_bytes} pages={} plan_capacity={} scratch={}；source与packed为不同预算域，GPU/RSS/全冷峰未测",
            crate::canvas_wgpu::scene::elapsed_ns(packing_started),
            mesh.geometry_paging_cpu_ns,
            mesh.vertices.len(),
            mesh.vertices.capacity(),
            mesh.indices.len(),
            mesh.indices.capacity(),
            mesh.vertices.capacity() as u64 * vertex_stride + mesh.indices.capacity() as u64 * 4,
            packed_vertices * vertex_stride + (packed_indices + packed_source_maps) * 4,
            cpu_capacity,
            mesh.geometry_pages.len(),
            plan.capacity() * std::mem::size_of::<[usize; 2]>(),
            if plan.is_empty() {
                0
            } else {
                mesh.vertices.len() * 12
            }
        );
        for (i, page) in mesh.geometry_pages.iter().enumerate() {
            eprintln!(
                "physical_page={i} vertices_len={} vertices_cap={} indices_len={} indices_cap={} source_map_len={} source_map_cap={}",
                page.vertices.len(),
                page.vertices.capacity(),
                page.indices.len(),
                page.indices.capacity(),
                page.source_vertices.as_ref().map_or(0, |v| v.len()),
                page.source_vertices.as_ref().map_or(0, |v| v.capacity())
            );
        }
    }
    Ok(())
}

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn pack(
    mesh: &mut SceneMesh,
    page_bytes: u64,
) -> Result<(), CanvasRenderError> {
    pack_with_limit(mesh, page_bytes, u64::MAX)
}

fn visit_geometry(
    packer: &mut GeometryPacker<'_>,
    cache: &mut HashMap<GeometryKey, (bool, Vec<GeometryDrawAddress>)>,
    triangles: &Range<u32>,
    edges: &Range<u32>,
    contours: bool,
    shared: Option<(GeometryDrawAddress, i32)>,
    mut emit: impl FnMut(GeometryDrawAddress, i32),
) -> Result<(), CanvasRenderError> {
    if let Some((address, base)) = shared {
        if contours {
            return Err(super::layout::invalid("共享地形页不支持作者面轮廓"));
        }
        emit(address, base);
        return Ok(());
    }
    let key = (triangles.start, triangles.end, edges.start, edges.end);
    let (declared, addresses) = match cache.entry(key) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => entry.insert((
            contours,
            packer.geometry_with_contours(triangles.clone(), edges.clone(), contours)?,
        )),
    };
    if *declared != contours {
        return Err(super::layout::invalid("同几何来源的轮廓资格冲突"));
    }
    for address in addresses.iter() {
        emit(address.clone(), 0);
    }
    Ok(())
}

fn as_u32(value: usize) -> Result<u32, CanvasRenderError> {
    u32::try_from(value).map_err(|_| super::layout::invalid("几何目录元素超过u32范围"))
}
