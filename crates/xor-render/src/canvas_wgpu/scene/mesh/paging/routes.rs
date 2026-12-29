//! 一次冷装配固定所有物理目录；同全局几何范围复用地址但不复制原实例。
use super::super::SceneMesh;
use super::packing::GeometryPacker;
use super::{GeometryDrawAddress, GeometryPageExtent, ScenePhysicalBin};
use crate::canvas_wgpu::{scene::visibility::lod::LodBinInput, CanvasRenderError};
use std::collections::HashMap;
use std::ops::Range;

mod geometry;
#[cfg(test)]
mod measurement;
use geometry::visit_geometry;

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
    let local = matches!(
        std::env::var("XOR_RENDER_SURFACE_FLOW").as_deref(),
        Ok("local" | "full")
    );
    pack_ordered(
        mesh,
        page_bytes,
        prepare_limit_bytes,
        cancel,
        Placement {
            stream: stream_pages,
            local,
        },
    )
}

/// 同一份放置规则贯穿预演与重放。蒙皮来源继续使用原始物理次序。
#[derive(Clone, Copy)]
pub(super) struct Placement {
    pub(super) stream: bool,
    pub(super) local: bool,
}

pub(super) fn pack_ordered(
    mesh: &mut SceneMesh,
    page_bytes: u64,
    prepare_limit_bytes: u64,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    mut placement: Placement,
) -> Result<(), CanvasRenderError> {
    crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
    let started = web_time::Instant::now();
    let shared =
        super::terrain_pages::TerrainPages::build(mesh, page_bytes, prepare_limit_bytes, cancel)?;
    let generic_limit = prepare_limit_bytes - shared.bytes;
    if !mesh.skinning.actors.is_empty() {
        placement = Placement {
            stream: false,
            local: false,
        };
    }
    let stream_pages = placement.stream;
    let plan = super::plan::build(mesh, page_bytes, generic_limit, &shared, cancel, placement)?;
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
    packer.group_wind = placement.local;
    let mut cache = geometry::Cache::new();
    let base = |packer: &mut GeometryPacker<'_>,
                cache: &mut geometry::Cache|
     -> Result<_, CanvasRenderError> {
        let mut base_bins = Vec::new();
        let mut base_fragments = Vec::with_capacity(mesh.batches.len());
        for (base_batch, batch) in mesh.batches.iter().enumerate() {
            let base_batch = as_u32(base_batch)?;
            let first = as_u32(base_bins.len())?;
            visit_geometry(
                packer,
                cache,
                &batch.indices,
                &batch.edge_indices,
                batch,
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
        Ok((base_bins, base_fragments))
    };
    let early = if placement.local {
        None
    } else {
        Some(base(&mut packer, &mut cache)?)
    };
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
            batch,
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
    let (base_bins, base_fragments) = match early {
        Some(done) => done,
        None => base(&mut packer, &mut cache)?,
    };
    let mut pages = packer.finish(!plan.is_empty())?;
    geometry::reuse_vertices(cache, &mut pages, page_bytes, generic_limit, cancel)?;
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
            .and_then(|v| {
                v.checked_add(page.positions.capacity() as u64 * size_of::<[f32; 3]>() as u64)
            })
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
    #[cfg(debug_assertions)]
    if std::env::var_os("XOR_RENDER_SURFACE_FLOW").is_some() {
        let vertex_bytes = pages
            .iter()
            .map(|p| std::mem::size_of_val(p.vertices.as_slice()))
            .sum::<usize>();
        let index_bytes = pages
            .iter()
            .map(|p| std::mem::size_of_val(p.indices.as_slice()))
            .sum::<usize>();
        eprintln!("[SurfaceFlow] stream={stream_pages} pages={} shared={} vertex_bytes={vertex_bytes} index_bytes={index_bytes} lod_first={}",pages.len(),pages.len()-plan.len(),placement.local);
    }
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
    measurement::report(
        mesh,
        plan.capacity(),
        plan.is_empty(),
        planning_ns,
        packing_started,
        cpu_capacity,
    );
    Ok(())
}

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn pack(
    mesh: &mut SceneMesh,
    page_bytes: u64,
) -> Result<(), CanvasRenderError> {
    pack_with_limit(mesh, page_bytes, u64::MAX)
}

fn as_u32(value: usize) -> Result<u32, CanvasRenderError> {
    u32::try_from(value).map_err(|_| super::layout::invalid("几何目录元素超过u32范围"))
}
