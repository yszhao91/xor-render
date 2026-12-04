//! R54原HashMap分页实现，仅用于独立真值和同输入计时。
//! 完整三角/边稳定切页；边已在完整submesh生成一次，这里不重新生成页缝边。
use crate::canvas_wgpu::scene::mesh::SceneVertex;
#[path = "oracle/remap.rs"]
mod remap;
use crate::canvas_wgpu::CanvasRenderError;
use crate::canvas_wgpu::scene::mesh::paging::{
    GeometryCpuPage, GeometryDrawAddress, GeometryPageLayout, GeometryPageSlot,
};
use remap::PageBuilder;
use std::ops::Range;

pub(in super::super) struct GeometryPacker<'a> {
    vertices: &'a [SceneVertex],
    indices: &'a [u32],
    layout: GeometryPageLayout,
    pages: Vec<GeometryCpuPage>,
    current: PageBuilder,
    prepare_limit_bytes: u64,
    used_bytes: u64,
    track_sources: bool,
}

impl<'a> GeometryPacker<'a> {
    pub(in super::super) fn new(
        vertices: &'a [SceneVertex],
        indices: &'a [u32],
        bytes: u64,
        prepare_limit_bytes: u64,
        track_sources: bool,
    ) -> Result<Self, CanvasRenderError> {
        Ok(Self {
            vertices,
            indices,
            layout: GeometryPageLayout::new(bytes)?,
            pages: Vec::new(),
            current: PageBuilder::with_sources(track_sources),
            prepare_limit_bytes,
            used_bytes: 0,
            track_sources,
        })
    }

    pub(in super::super) fn geometry(
        &mut self,
        triangles: Range<u32>,
        edges: Range<u32>,
    ) -> Result<Vec<GeometryDrawAddress>, CanvasRenderError> {
        let indices = self.indices;
        crate::canvas_wgpu::scene::mesh::paging::validation::source_ranges(
            indices, &triangles, &edges,
        )?;
        let tri = &indices[triangles.start as usize..triangles.end as usize];
        let edge = &indices[edges.start as usize..edges.end as usize];
        let count = tri.len().checked_add(edge.len()).ok_or_else(|| {
            crate::canvas_wgpu::scene::mesh::paging::layout::invalid("几何页来源项数溢出")
        })?;
        let (fits_empty, fits_current) =
            self.current
                .complete_fits(tri.iter().chain(edge).copied(), count, &self.layout);
        if fits_empty && !fits_current {
            self.flush()?;
        }
        let mut addresses = Vec::new();
        let mut address = self.address()?;
        for (range, stride, surface) in [(triangles, 3, true), (edges, 2, false)] {
            for start in (range.start..range.end).step_by(stride) {
                let primitive = &indices[start as usize..start as usize + stride];
                let mut prepared = self.current.prepare_primitive(primitive)?;
                if !prepared.fits(&self.layout) {
                    let _released_prepared = prepared;
                    if !address.triangles.is_empty() || !address.edges.is_empty() {
                        addresses.push(address);
                    }
                    self.flush()?;
                    address = self.address()?;
                    prepared = self.current.prepare_primitive(primitive)?;
                    if !prepared.fits(&self.layout) {
                        return Err(crate::canvas_wgpu::scene::mesh::paging::layout::capacity(
                            "几何页完整图元",
                            prepared.required_page_bytes(),
                            self.layout.bytes,
                        ));
                    }
                }
                // 页间复制也占CPU准备内存；先按实际新增元素止损，GPU仍另按descriptor准入。
                let used_bytes = self
                    .used_bytes
                    .checked_add(prepared.additional_bytes())
                    .ok_or_else(|| {
                        crate::canvas_wgpu::scene::mesh::paging::layout::invalid(
                            "几何页CPU准备容量溢出",
                        )
                    })?;
                if used_bytes > self.prepare_limit_bytes {
                    return Err(crate::canvas_wgpu::scene::mesh::paging::layout::capacity(
                        "几何页CPU准备",
                        used_bytes,
                        self.prepare_limit_bytes,
                    ));
                }
                prepared.append(self.vertices)?;
                self.used_bytes = used_bytes;
                let end = self.current.indices.len() as u32;
                if surface {
                    address.triangles.end = end;
                    address.edges = end..end;
                } else {
                    address.edges.end = end;
                }
            }
        }
        // 空几何仍有明确owner行，以便严格每层验证；实际空描述容量由资源域收费。
        if addresses.is_empty() || !address.triangles.is_empty() || !address.edges.is_empty() {
            addresses.push(address);
        }
        Ok(addresses)
    }

    fn address(&self) -> Result<GeometryDrawAddress, CanvasRenderError> {
        let page = u32::try_from(self.pages.len()).map_err(|_| {
            crate::canvas_wgpu::scene::mesh::paging::layout::invalid("几何页目录超过u32范围")
        })?;
        let first = self.current.indices.len() as u32;
        Ok(GeometryDrawAddress {
            page: GeometryPageSlot(page),
            triangles: first..first,
            edges: first..first,
        })
    }

    fn flush(&mut self) -> Result<(), CanvasRenderError> {
        if self.current.indices.is_empty() {
            return Ok(());
        }
        u32::try_from(self.pages.len() + 1).map_err(|_| {
            crate::canvas_wgpu::scene::mesh::paging::layout::invalid("几何页目录超过u32范围")
        })?;
        let current = std::mem::replace(
            &mut self.current,
            PageBuilder::with_sources(self.track_sources),
        );
        self.pages.push(current.finish());
        Ok(())
    }

    pub(in super::super) fn finish(
        mut self,
        has_bins: bool,
    ) -> Result<Vec<GeometryCpuPage>, CanvasRenderError> {
        if !self.current.indices.is_empty() || has_bins && self.pages.is_empty() {
            u32::try_from(self.pages.len() + 1).map_err(|_| {
                crate::canvas_wgpu::scene::mesh::paging::layout::invalid("几何页目录超过u32范围")
            })?;
            self.pages.push(std::mem::take(&mut self.current).finish());
        }
        crate::canvas_wgpu::scene::mesh::paging::validation::pages(&self.pages, &self.layout)?;
        Ok(self.pages)
    }
}
