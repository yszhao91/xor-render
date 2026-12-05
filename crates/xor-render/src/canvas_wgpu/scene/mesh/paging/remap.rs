//! 每页按原索引首次出现次序重定位，逐字保留全部属性及三角绕序。
use super::super::SceneVertex;
use super::{GeometryCpuPage, GeometryPageLayout};
use crate::canvas_wgpu::CanvasRenderError;
mod dense;
mod exact;
use dense::DenseRemap;

pub(super) struct PageBuilder {
    pub(super) vertices: Vec<SceneVertex>,
    pub(super) indices: Vec<u32>,
    remap: DenseRemap,
    source_vertices: Option<Vec<u32>>,
    // [VB项数, IB项数]：计划模式无大Vec，重播模式与实际写入逐图元同步。
    counts: [usize; 2],
    planning: bool,
    exact: Option<[usize; 2]>,
}

impl PageBuilder {
    pub(super) fn with_sources(
        enabled: bool,
        source_count: usize,
        limit: u64,
    ) -> Result<Self, CanvasRenderError> {
        Ok(Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            remap: DenseRemap::new(source_count, limit)?,
            source_vertices: enabled.then(Vec::new),
            counts: [0, 0],
            planning: false,
            exact: None,
        })
    }
    pub(super) fn scratch_bytes(&self) -> u64 {
        self.remap.bytes()
    }
    /// 只移出已完成页；同一有界索引表保留给下一页。
    pub(super) fn take_page(&mut self) -> GeometryCpuPage {
        self.remap.next_page();
        self.counts = [0, 0];
        self.exact = None;
        GeometryCpuPage {
            vertices: std::mem::take(&mut self.vertices),
            indices: std::mem::take(&mut self.indices),
            source_vertices: self.source_vertices.as_mut().map(std::mem::take),
        }
    }
    /// 每个完整三角/边只查询一次现有映射，票据独占当前页直至消费或放弃。
    #[cfg(test)]
    pub(super) fn prepare_primitive<'a>(
        &'a mut self,
        primitive: &'a [u32],
    ) -> Result<PrimitiveAppend<'a>, CanvasRenderError> {
        self.prepare_primitive_with_contours(primitive, false)
    }

    /// 正式去索引Surface的corner由同次原分页映射保持；不从坐标推断角序。
    pub(super) fn prepare_primitive_with_contours<'a>(
        &'a mut self,
        primitive: &'a [u32],
        contours: bool,
    ) -> Result<PrimitiveAppend<'a>, CanvasRenderError> {
        if !matches!(primitive.len(), 2 | 3) {
            return Err(super::layout::invalid("几何页只接收完整三角或边"));
        }
        if contours && primitive.len() != 3 {
            return Err(super::layout::invalid("轮廓来源必须是完整三角"));
        }
        let mut padding = if contours && self.remap.mapped(primitive[0])?.is_none() {
            (3 - self.counts[0] % 3) % 3
        } else {
            0
        };
        let mut local = [0; 3];
        let mut new_sources = [0; 3];
        let mut added = 0;
        for (i, &index) in primitive.iter().enumerate() {
            local[i] = if let Some(mapped) = self.remap.mapped(index)? {
                mapped
            } else if let Some(j) = primitive[..i]
                .iter()
                .position(|&previous| previous == index)
            {
                local[j]
            } else {
                let mapped = (self.counts[0] + padding + added) as u32;
                new_sources[added] = index;
                added += 1;
                mapped
            };
        }
        if contours
            && local
                .iter()
                .enumerate()
                .any(|(i, index)| index % 3 != i as u32)
        {
            // 边或邻三角可能先用同一作者顶点占了另一个 corner。已有索引仍指向原行；
            // 本三角单独追加三个连续的对齐副本，两遍计划均按实际副本及 padding 计费。
            padding = (3 - self.counts[0] % 3) % 3;
            let start = self.counts[0] + padding;
            for (i, &index) in primitive.iter().enumerate() {
                new_sources[i] = index;
                local[i] = (start + i) as u32;
            }
            added = 3;
        }
        Ok(PrimitiveAppend {
            page: self,
            primitive,
            local,
            new_sources,
            added,
            padding,
        })
    }

    /// 完整片段放不下当前页但能放新页时先换页，避免只为用尽尾部把小网格切碎。
    pub(super) fn complete_fits(
        &mut self,
        indices: impl Iterator<Item = u32>,
        count: usize,
        layout: &GeometryPageLayout,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<(bool, bool), CanvasRenderError> {
        if count > layout.indices {
            return Ok((false, false));
        }
        self.remap.next_probe();
        let mut unique = 0;
        let mut additional = 0;
        for (ordinal, index) in indices.enumerate() {
            if ordinal % 4096 == 0 {
                crate::canvas_wgpu::scene::cpu_preparation::checkpoint(cancel)?;
            }
            if !self.remap.seen(index)? {
                unique += 1;
                if self.remap.mapped(index)?.is_none() {
                    additional += 1;
                }
            }
            if unique > layout.vertices {
                return Ok((false, false));
            }
        }
        Ok((
            true,
            self.counts[1] + count <= layout.indices
                && self.counts[0] + additional <= layout.vertices,
        ))
    }

    #[cfg(test)]
    pub(super) fn finish(self) -> GeometryCpuPage {
        GeometryCpuPage {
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
    padding: usize,
}
impl PrimitiveAppend<'_> {
    pub(super) fn fits(&self, layout: &GeometryPageLayout) -> bool {
        self.page.counts[0] + self.added + self.padding <= layout.vertices
            && self.page.counts[1] + self.primitive.len() <= layout.indices
    }
    pub(super) fn required_page_bytes(&self) -> u64 {
        ((self.added + self.padding) as u64 * std::mem::size_of::<SceneVertex>() as u64)
            .max(self.primitive.len() as u64 * 4)
    }
    pub(super) fn additional_bytes(&self) -> u64 {
        (self.added + self.padding) as u64
            * (std::mem::size_of::<SceneVertex>() as u64
                + u64::from(self.page.source_vertices.is_some()) * 4)
            + self.primitive.len() as u64 * 4
    }
    pub(super) fn append(self, source: &[SceneVertex]) -> Result<(), CanvasRenderError> {
        if self.page.exact.is_some_and(|n| {
            self.page.counts[0] + self.added + self.padding > n[0]
                || self.page.counts[1] + self.primitive.len() > n[1]
        }) {
            return Err(super::layout::invalid(
                "分页重播超过原精确计划，禁止隐式扩容",
            ));
        }
        // 保留每原索引边界检查；全合法才修改本页，源及绕序不由临时表枚举决定。
        for &index in self.primitive {
            if source.get(index as usize).is_none() {
                return Err(super::layout::invalid("几何页原索引越过完整CPU顶点域"));
            }
        }
        for _ in 0..self.padding {
            self.page.counts[0] += 1;
            if !self.page.planning {
                self.page.vertices.push(source[self.primitive[0] as usize]);
                if let Some(sources) = &mut self.page.source_vertices {
                    sources.push(self.primitive[0]);
                }
            }
        }
        for &index in &self.new_sources[..self.added] {
            let local = self.page.counts[0] as u32;
            self.page.remap.insert(index, local);
            self.page.counts[0] += 1;
            if !self.page.planning {
                self.page.vertices.push(source[index as usize]);
                if let Some(sources) = &mut self.page.source_vertices {
                    sources.push(index);
                }
            }
        }
        self.page.counts[1] += self.primitive.len();
        if !self.page.planning {
            self.page
                .indices
                .extend_from_slice(&self.local[..self.primitive.len()]);
        }
        Ok(())
    }
}
