//! 完整三角/边稳定切页；边已在完整submesh生成一次，这里不重新生成页缝边。
use super::super::SceneVertex;
use super::remap::PageBuilder;
use super::{GeometryCpuPage, GeometryDrawAddress, GeometryPageLayout, GeometryPageSlot};
use crate::canvas_wgpu::CanvasRenderError;
use std::ops::Range;
mod planning;

pub(super) struct GeometryPacker<'a> {
    vertices: &'a [SceneVertex],
    indices: &'a [u32],
    layout: GeometryPageLayout,
    pages: Vec<GeometryCpuPage>,
    current: PageBuilder,
    prepare_limit_bytes: u64,
    used_bytes: u64,
    planning: bool,
    plans: Vec<[usize; 2]>,
    expected: Option<&'a [[usize; 2]]>,
    plan_bytes: u64,
    physical_bytes: u64,
    directory_bytes: u64,
    pub(super) stream_pages: bool,
    pub(super) group_wind: bool,
    wind_page: bool,
    cancel: Option<&'a std::sync::atomic::AtomicBool>,
}

impl<'a> GeometryPacker<'a> {
    pub(super) fn new(
        vertices: &'a [SceneVertex],
        indices: &'a [u32],
        bytes: u64,
        prepare_limit_bytes: u64,
        track_sources: bool,
    ) -> Result<Self, CanvasRenderError> {
        let current =
            PageBuilder::with_sources(track_sources, vertices.len(), prepare_limit_bytes)?;
        let scratch_bytes = current.scratch_bytes();
        Ok(Self {
            vertices,
            indices,
            layout: GeometryPageLayout::new(bytes)?,
            pages: Vec::new(),
            current,
            prepare_limit_bytes,
            used_bytes: scratch_bytes,
            planning: false,
            plans: Vec::new(),
            expected: None,
            plan_bytes: 0,
            physical_bytes: 0,
            directory_bytes: 0,
            cancel: None,
            stream_pages: false,
            group_wind: false,
            wind_page: false,
        })
    }

    /// 同两遍计划借原取消，不创建任务或常驻状态。
    pub(super) fn with_cancel(mut self, cancel: Option<&'a std::sync::atomic::AtomicBool>) -> Self {
        self.cancel = cancel;
        self
    }
    #[cfg(test)]
    pub(super) fn geometry(
        &mut self,
        triangles: Range<u32>,
        edges: Range<u32>,
    ) -> Result<Vec<GeometryDrawAddress>, CanvasRenderError> {
        self.geometry_with_contours(triangles, edges, false, false)
    }
    pub(super) fn geometry_with_contours(
        &mut self,
        triangles: Range<u32>,
        edges: Range<u32>,
        contours: bool,
        rigid_wind: bool,
    ) -> Result<Vec<GeometryDrawAddress>, CanvasRenderError> {
        let indices = self.indices;
        super::validation::source_ranges(indices, &triangles, &edges)?;
        let tri = &indices[triangles.start as usize..triangles.end as usize];
        let edge = &indices[edges.start as usize..edges.end as usize];
        let count = tri
            .len()
            .checked_add(edge.len())
            .ok_or_else(|| super::layout::invalid("几何页来源项数溢出"))?;
        // 流送世界的大块静态几何独立换页。小物件继续合批，预演与实装共用此边界。
        const LARGE: usize = 64 * 1024 / size_of::<u32>();
        if self.stream_pages && count != 0 {
            // 只聚集刚性风动物体。同一原型不同子网格仍保留各自的材质、地址和首遇次序。
            // 预留完整 IB、表面、深度三段，超过目标的单一图元组仍按真实 VB/IB 界限拆分。
            let wind = self.group_wind && rigid_wind;
            let existing = self.current.counts()[1];
            let separate = if wind {
                let target = (self.layout.indices / 3).min(LARGE * 16);
                existing.saturating_add(count) > target
            } else {
                count >= LARGE || existing >= LARGE
            };
            if wind != self.wind_page || separate {
                self.flush()?;
            }
            self.wind_page = wind;
        }
        let (fits_empty, fits_current) = self.current.complete_fits(
            tri.iter().chain(edge).copied(),
            count,
            &self.layout,
            self.cancel,
        )?;
        if fits_empty && !fits_current {
            self.flush()?;
        }
        let mut addresses = Vec::new();
        let mut address = self.address()?;
        for (range, stride, surface) in [(triangles, 3, true), (edges, 2, false)] {
            for (ordinal, start) in (range.start..range.end).step_by(stride).enumerate() {
                if ordinal % 4096 == 0 {
                    crate::canvas_wgpu::scene::cpu_preparation::checkpoint(self.cancel)?;
                }
                let primitive = &indices[start as usize..start as usize + stride];
                let mut prepared = self
                    .current
                    .prepare_primitive_with_contours(primitive, contours && surface)?;
                if !prepared.fits(&self.layout) {
                    // 准备视图没有析构副作用；移动后不再使用，让借用在flush之前结束。
                    let _released_prepared = prepared;
                    if !self.planning
                        && (!address.triangles.is_empty() || !address.edges.is_empty())
                    {
                        addresses.push(address);
                    }
                    self.flush()?;
                    address = self.address()?;
                    prepared = self
                        .current
                        .prepare_primitive_with_contours(primitive, contours && surface)?;
                    if !prepared.fits(&self.layout) {
                        return Err(super::layout::capacity(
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
                    .ok_or_else(|| super::layout::invalid("几何页CPU准备容量溢出"))?;
                if used_bytes > self.prepare_limit_bytes {
                    return Err(super::layout::capacity(
                        "几何页CPU准备",
                        used_bytes,
                        self.prepare_limit_bytes,
                    ));
                }
                prepared.append(self.vertices)?;
                self.used_bytes = used_bytes;
                let end = self.current.counts()[1] as u32;
                if surface {
                    address.triangles.end = end;
                    address.edges = end..end;
                } else {
                    address.edges.end = end;
                }
            }
        }
        // 空几何仍有明确owner行，以便严格每层验证；实际空描述容量由资源域收费。
        if !self.planning
            && (addresses.is_empty() || !address.triangles.is_empty() || !address.edges.is_empty())
        {
            addresses.push(address);
        }
        Ok(addresses)
    }

    fn address(&self) -> Result<GeometryDrawAddress, CanvasRenderError> {
        let page = u32::try_from(self.page_count())
            .map_err(|_| super::layout::invalid("几何页目录超过u32范围"))?;
        let first = self.current.counts()[1] as u32;
        Ok(GeometryDrawAddress {
            page: GeometryPageSlot(page),
            triangles: first..first,
            edges: first..first,
        })
    }

    fn flush(&mut self) -> Result<(), CanvasRenderError> {
        if self.current.counts()[1] == 0 {
            return Ok(());
        }
        u32::try_from(self.page_count() + 1)
            .map_err(|_| super::layout::invalid("几何页目录超过u32范围"))?;
        self.commit_page(false)
    }

    pub(super) fn finish(
        mut self,
        has_bins: bool,
    ) -> Result<Vec<GeometryCpuPage>, CanvasRenderError> {
        if self.current.counts()[1] != 0 || has_bins && self.pages.is_empty() {
            u32::try_from(self.pages.len() + 1)
                .map_err(|_| super::layout::invalid("几何页目录超过u32范围"))?;
            self.commit_page(true)?;
        }
        if self.expected.is_some_and(|p| p.len() != self.pages.len()) {
            return Err(super::layout::invalid("分页重播页数不等于精确计划"));
        }
        super::validation::pages(&self.pages, &self.layout)?;
        // 临时表与所有已分配页同时存活；按真实Vec容量联合校核，不遗漏跨页scratch。
        let peak = self
            .pages
            .iter()
            .try_fold(
                self.current.scratch_bytes()
                    + self.plan_bytes
                    + self.pages.capacity() as u64 * std::mem::size_of::<GeometryCpuPage>() as u64,
                |n, p| {
                    n.checked_add(
                        p.vertices.capacity() as u64 * std::mem::size_of::<SceneVertex>() as u64,
                    )?
                    .checked_add(p.indices.capacity() as u64 * 4)?
                    .checked_add(
                        p.source_vertices
                            .as_ref()
                            .map_or(0, |v| v.capacity() as u64 * 4),
                    )
                },
            )
            .ok_or_else(|| super::layout::invalid("分页临时表与实际页容量溢出"))?;
        if peak > self.prepare_limit_bytes {
            return Err(super::layout::capacity(
                "分页临时表与实际页联合容量",
                peak,
                self.prepare_limit_bytes,
            ));
        }
        Ok(self.pages)
    }
}

#[cfg(test)]
#[test]
fn adjacent_wind_ranges_share_only_their_streaming_page() {
    use bytemuck::Zeroable;
    let vertices = [SceneVertex::zeroed(); 3];
    let indices = [0, 1, 2].repeat(20000);
    for group in [false, true] {
        let mut p =
            GeometryPacker::new(&vertices, &indices, 1024 * 1024, 4 * 1024 * 1024, false).unwrap();
        p.stream_pages = true;
        p.group_wind = group;
        let mut slots = Vec::new();
        for (i, wind) in [false, true, true, false].into_iter().enumerate() {
            let start = i as u32 * 15000;
            let range = start..start + 15000;
            let a = p.geometry_with_contours(range, 0..0, false, wind).unwrap();
            slots.push(a[0].page.0);
        }
        assert_eq!(slots, if group { [0, 1, 1, 2] } else { [0, 0, 1, 1] });
        let pages = p.finish(true).unwrap();
        assert_eq!(
            pages.iter().map(|p| p.indices.len()).sum::<usize>(),
            indices.len()
        );
    }
}
