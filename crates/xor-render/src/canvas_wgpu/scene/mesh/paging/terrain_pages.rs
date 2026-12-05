//! 规则地形一页保留一份三角/边接缝银行。块的细层用页内绝对索引供原阴影等路径消费。
use super::super::SceneMesh;
use super::{GeometryCpuPage, GeometryDrawAddress, GeometryPageLayout, GeometryPageSlot, layout};
use crate::canvas_wgpu::{
    CanvasRenderError,
    scene::{
        cpu_preparation::checkpoint,
        terrain::geometry::shared::{SharedTerrainGrid, SharedTerrainPatch, local},
    },
};
use std::{ops::Range, sync::atomic::AtomicBool};

struct Route {
    fine: Range<u32>,
    edges: Range<u32>,
    bank: Range<u32>,
    address: GeometryDrawAddress,
    base_vertex: i32,
}

pub(super) struct TerrainPages {
    pub(super) pages: Vec<GeometryCpuPage>,
    routes: Vec<Route>,
    pub(super) bytes: u64,
}

impl TerrainPages {
    pub(super) fn build(
        mesh: &SceneMesh,
        page_bytes: u64,
        limit: u64,
        cancel: Option<&AtomicBool>,
    ) -> Result<Self, CanvasRenderError> {
        let layout = GeometryPageLayout::new(page_bytes)?;
        let mut page_count = 0usize;
        let mut patch_count = 0usize;
        for grid in &mesh.terrain_grids {
            page_count = page_count
                .checked_add(
                    grid.patches
                        .len()
                        .div_ceil(patches_per_page(grid, &layout)?),
                )
                .ok_or_else(invalid)?;
            patch_count = patch_count
                .checked_add(grid.patches.len())
                .ok_or_else(invalid)?;
        }
        let mut allowance = limit;
        let mut pages = allocate(page_count, &mut allowance)?;
        let mut routes = allocate(patch_count, &mut allowance)?;
        for grid in &mesh.terrain_grids {
            let per_page = patches_per_page(grid, &layout)?;
            let template = slice(&mesh.indices, &grid.bank)?;
            for patches in grid.patches.chunks(per_page) {
                checkpoint(cancel)?;
                let vertices = patches.len() * (grid.side * grid.side) as usize;
                let indices = patches
                    .iter()
                    .fold(template.len(), |n, p| n + p.triangles.len() + p.edges.len());
                let mut page = GeometryCpuPage {
                    vertices: allocate(vertices, &mut allowance)?,
                    indices: allocate(indices, &mut allowance)?,
                    source_vertices: (!mesh.skinning.actors.is_empty())
                        .then(|| allocate(vertices, &mut allowance))
                        .transpose()?,
                };
                page.indices.extend_from_slice(template);
                let slot = GeometryPageSlot(u32::try_from(pages.len()).map_err(|_| invalid())?);
                for patch in patches {
                    checkpoint(cancel)?;
                    let base_vertex = i32::try_from(page.vertices.len()).map_err(|_| invalid())?;
                    append_vertices(mesh, grid, patch, &mut page)?;
                    let triangles = append_fine(
                        slice(&mesh.indices, &patch.triangles)?,
                        grid,
                        patch.origin,
                        base_vertex as u32,
                        &mut page.indices,
                    )?;
                    let edges = append_fine(
                        slice(&mesh.indices, &patch.edges)?,
                        grid,
                        patch.origin,
                        base_vertex as u32,
                        &mut page.indices,
                    )?;
                    routes.push(Route {
                        fine: patch.triangles.clone(),
                        edges: patch.edges.clone(),
                        bank: grid.bank.clone(),
                        address: GeometryDrawAddress {
                            page: slot,
                            triangles,
                            edges,
                        },
                        base_vertex,
                    });
                }
                pages.push(page);
            }
        }
        routes.sort_unstable_by_key(|r| r.fine.start);
        Ok(Self {
            pages,
            routes,
            bytes: limit - allowance,
        })
    }
    /// 交付页时同时释放冷建的块查找目录。
    pub(super) fn into_pages(self) -> Vec<GeometryCpuPage> {
        self.pages
    }
    /// 页序号在与通用几何页合并后平移；细层的 base vertex 固定为零。
    pub(super) fn address(
        &self,
        fine_start: u32,
        triangles: &Range<u32>,
        edges: &Range<u32>,
        page_offset: u32,
    ) -> Option<(GeometryDrawAddress, i32)> {
        let route = &self.routes[self
            .routes
            .binary_search_by_key(&fine_start, |r| r.fine.start)
            .ok()?];
        let mut address = route.address.clone();
        address.page.0 = address.page.0.checked_add(page_offset)?;
        if *triangles == route.fine && *edges == route.edges {
            return Some((address, 0));
        }
        let relative = |r: &Range<u32>| {
            (r.start >= route.bank.start && r.start <= r.end && r.end <= route.bank.end)
                .then(|| r.start - route.bank.start..r.end - route.bank.start)
        };
        address.triangles = relative(triangles)?;
        address.edges = relative(edges)?;
        Some((address, route.base_vertex))
    }
}

fn patches_per_page(
    grid: &SharedTerrainGrid,
    layout: &GeometryPageLayout,
) -> Result<usize, CanvasRenderError> {
    let vertices = (grid.side * grid.side) as usize;
    let fine = grid
        .patches
        .iter()
        .map(|p| p.triangles.len() + p.edges.len())
        .max()
        .filter(|&n| n > 0)
        .ok_or_else(invalid)?;
    let count = (layout.vertices.min(i32::MAX as usize) / vertices).min(
        layout
            .indices
            .checked_sub(grid.bank.len())
            .ok_or_else(invalid)?
            / fine,
    );
    if count == 0 {
        return Err(invalid());
    }
    Ok(count)
}
fn append_vertices(
    mesh: &SceneMesh,
    grid: &SharedTerrainGrid,
    patch: &SharedTerrainPatch,
    page: &mut GeometryCpuPage,
) -> Result<(), CanvasRenderError> {
    for row in 0..grid.side {
        let first = patch
            .origin
            .checked_add(row.checked_mul(grid.width).ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
        let end = first.checked_add(grid.side).ok_or_else(invalid)?;
        page.vertices
            .extend_from_slice(slice(&mesh.vertices, &(first..end))?);
        if let Some(map) = &mut page.source_vertices {
            map.extend(first..end);
        }
    }
    Ok(())
}
fn append_fine(
    source: &[u32],
    grid: &SharedTerrainGrid,
    origin: u32,
    base: u32,
    output: &mut Vec<u32>,
) -> Result<Range<u32>, CanvasRenderError> {
    let first = u32::try_from(output.len()).map_err(|_| invalid())?;
    for &vertex in source {
        let relative = vertex.checked_sub(origin).ok_or_else(invalid)?;
        output.push(base + local(relative, grid.width, grid.side)?);
    }
    Ok(first..u32::try_from(output.len()).map_err(|_| invalid())?)
}
fn slice<'a, T>(array: &'a [T], range: &Range<u32>) -> Result<&'a [T], CanvasRenderError> {
    array
        .get(range.start as usize..range.end as usize)
        .ok_or_else(invalid)
}
fn allocate<T>(items: usize, remaining: &mut u64) -> Result<Vec<T>, CanvasRenderError> {
    let needed = (items as u64)
        .checked_mul(size_of::<T>() as u64)
        .ok_or_else(invalid)?;
    if needed > *remaining {
        return Err(layout::capacity("地形共享几何分页", needed, *remaining));
    }
    let mut v = Vec::new();
    v.try_reserve_exact(items).map_err(|_| invalid())?;
    *remaining = remaining
        .checked_sub(v.capacity() as u64 * size_of::<T>() as u64)
        .ok_or_else(invalid)?;
    Ok(v)
}
fn invalid() -> CanvasRenderError {
    layout::invalid("地形共享几何页地址或费用无效")
}
