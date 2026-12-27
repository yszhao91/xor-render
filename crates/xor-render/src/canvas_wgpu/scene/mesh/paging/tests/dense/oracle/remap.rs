//! R54集合式映射真值；不由生产模块引用。
//! 每页按原索引首次出现次序重定位，逐字保留全部属性及三角绕序。
use crate::canvas_wgpu::scene::mesh::paging::{GeometryCpuPage, GeometryPageLayout};
use crate::canvas_wgpu::scene::mesh::SceneVertex;
use crate::canvas_wgpu::CanvasRenderError;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct PageBuilder {
    pub(super) vertices: Vec<SceneVertex>,
    pub(super) indices: Vec<u32>,
    remap: HashMap<u32, u32>,
    source_vertices: Option<Vec<u32>>,
}

impl PageBuilder {
    pub(super) fn with_sources(enabled: bool) -> Self {
        Self {
            source_vertices: enabled.then(Vec::new),
            ..Self::default()
        }
    }
    /// 每个完整三角/边只查询一次现有映射，票据独占当前页直至消费或放弃。
    pub(super) fn prepare_primitive<'a>(
        &'a mut self,
        primitive: &'a [u32],
    ) -> Result<PrimitiveAppend<'a>, CanvasRenderError> {
        if !matches!(primitive.len(), 2 | 3) {
            return Err(crate::canvas_wgpu::scene::mesh::paging::layout::invalid(
                "几何页只接收完整三角或边",
            ));
        }
        let mut local = [0; 3];
        let mut new_sources = [0; 3];
        let mut added = 0;
        for (i, &index) in primitive.iter().enumerate() {
            local[i] = if let Some(&mapped) = self.remap.get(&index) {
                mapped
            } else if let Some(j) = primitive[..i]
                .iter()
                .position(|&previous| previous == index)
            {
                local[j]
            } else {
                let mapped = (self.vertices.len() + added) as u32;
                new_sources[added] = index;
                added += 1;
                mapped
            };
        }
        Ok(PrimitiveAppend {
            page: self,
            primitive,
            local,
            new_sources,
            added,
        })
    }

    /// 完整片段放不下当前页但能放新页时先换页，避免只为用尽尾部把小网格切碎。
    pub(super) fn complete_fits(
        &self,
        indices: impl Iterator<Item = u32>,
        count: usize,
        layout: &GeometryPageLayout,
    ) -> (bool, bool) {
        if count > layout.indices {
            return (false, false);
        }
        let mut unique = HashSet::new();
        let mut additional = 0;
        for index in indices {
            if unique.insert(index) && !self.remap.contains_key(&index) {
                additional += 1;
            }
            if unique.len() > layout.vertices {
                return (false, false);
            }
        }
        (
            true,
            self.indices.len() + count <= layout.indices
                && self.vertices.len() + additional <= layout.vertices,
        )
    }

    pub(super) fn finish(self) -> GeometryCpuPage {
        GeometryCpuPage {
            surface_offset: 0,
            depth_offset: 0,
            positions: Vec::new(),
            vertices: self.vertices,
            indices: self.indices,
            source_vertices: self.source_vertices,
        }
    }
}

/// 只借当前页与2/3项原索引，不分配堆缓存；可变借用禁止页变化后使用旧映射。
pub(super) struct PrimitiveAppend<'a> {
    page: &'a mut PageBuilder,
    primitive: &'a [u32],
    local: [u32; 3],
    new_sources: [u32; 3],
    added: usize,
}
impl PrimitiveAppend<'_> {
    pub(super) fn fits(&self, layout: &GeometryPageLayout) -> bool {
        self.page.vertices.len() + self.added <= layout.vertices
            && self.page.indices.len() + self.primitive.len() <= layout.indices
    }
    pub(super) fn required_page_bytes(&self) -> u64 {
        (self.added as u64 * std::mem::size_of::<SceneVertex>() as u64)
            .max(self.primitive.len() as u64 * 4)
    }
    pub(super) fn additional_bytes(&self) -> u64 {
        self.added as u64
            * (std::mem::size_of::<SceneVertex>() as u64
                + u64::from(self.page.source_vertices.is_some()) * 4)
            + self.primitive.len() as u64 * 4
    }
    pub(super) fn append(self, source: &[SceneVertex]) -> Result<(), CanvasRenderError> {
        // 保留每原索引边界检查；全合法才修改本页，源及绕序不由HashMap枚举决定。
        for &index in self.primitive {
            if source.get(index as usize).is_none() {
                return Err(crate::canvas_wgpu::scene::mesh::paging::layout::invalid(
                    "几何页原索引越过完整CPU顶点域",
                ));
            }
        }
        for &index in &self.new_sources[..self.added] {
            let local = self.page.vertices.len() as u32;
            self.page.remap.insert(index, local);
            self.page.vertices.push(source[index as usize]);
            if let Some(sources) = &mut self.page.source_vertices {
                sources.push(index);
            }
        }
        self.page
            .indices
            .extend_from_slice(&self.local[..self.primitive.len()]);
        Ok(())
    }
}
