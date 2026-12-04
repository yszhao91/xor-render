//! 页内范围与CPU图元域独立验证；完整来源覆盖由私有顺序打包器保证。
use super::{GeometryCpuPage, GeometryDrawAddress, GeometryPageExtent, GeometryPageLayout};
use crate::canvas_wgpu::CanvasRenderError;
use std::ops::Range;

pub(super) fn source_ranges(
    indices: &[u32],
    tri: &Range<u32>,
    edge: &Range<u32>,
) -> Result<(), CanvasRenderError> {
    if tri.start > tri.end
        || edge.start > edge.end
        || tri.end as usize > indices.len()
        || edge.end as usize > indices.len()
        || !(tri.end - tri.start).is_multiple_of(3)
        || !(edge.end - edge.start).is_multiple_of(2)
    {
        return Err(super::layout::invalid("几何页原三角/边范围无效"));
    }
    Ok(())
}

pub(super) fn pages(
    pages: &[GeometryCpuPage],
    layout: &GeometryPageLayout,
) -> Result<(), CanvasRenderError> {
    for page in pages {
        if page.vertices.len() > layout.vertices
            || page.indices.len() > layout.indices
            || page
                .indices
                .iter()
                .any(|&index| index as usize >= page.vertices.len())
        {
            return Err(super::layout::invalid("几何页容量或页内顶点地址无效"));
        }
    }
    Ok(())
}

/// 可由目录准入调用；used范围不能替代实际Buffer descriptor容量记账。
pub(in crate::canvas_wgpu::scene) fn address(
    address: &GeometryDrawAddress,
    pages: &[GeometryPageExtent],
) -> Result<(), CanvasRenderError> {
    let extent = pages
        .get(address.page.0 as usize)
        .ok_or_else(|| super::layout::invalid("几何片段引用不存在的页"))?;
    if address.triangles.start > address.triangles.end
        || address.edges.start > address.edges.end
        || address.triangles.end > extent.indices
        || address.edges.end > extent.indices
        || !(address.triangles.end - address.triangles.start).is_multiple_of(3)
        || !(address.edges.end - address.edges.start).is_multiple_of(2)
    {
        return Err(super::layout::invalid("几何片段页内三角/边范围无效"));
    }
    Ok(())
}
