//! 第一遍只运行相同映射/图元逻辑；第二遍精确预留，不能靠末尾shrink伪造峰值。
use super::{PageBuilder, SceneVertex};
use crate::canvas_wgpu::CanvasRenderError;

impl PageBuilder {
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn set_planning(&mut self) {
        self.planning = true;
    }
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn counts(&self) -> [usize; 2] {
        self.counts
    }
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn capacity_bytes(&self) -> u64 {
        self.vertices.capacity() as u64 * std::mem::size_of::<SceneVertex>() as u64
            + self.indices.capacity() as u64 * 4
            + self
                .source_vertices
                .as_ref()
                .map_or(0, |s| s.capacity() as u64 * 4)
    }
    /// 本页为空才允许分配；没有旧页分配与新页重分配的隐藏同时存活。
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn reserve_page(
        &mut self,
        counts: [usize; 2],
        allowance: u64,
    ) -> Result<(), CanvasRenderError> {
        let invalid = || super::super::layout::invalid("分页精确计划/容量无效");
        if self.counts != [0, 0] || self.capacity_bytes() != 0 {
            return Err(invalid());
        }
        let vertex_stride = std::mem::size_of::<SceneVertex>() as u64
            + u64::from(self.source_vertices.is_some()) * 4;
        let required = (counts[0] as u64)
            .checked_mul(vertex_stride)
            .and_then(|n| n.checked_add((counts[1] as u64).checked_mul(4)?))
            .ok_or_else(invalid)?;
        if required > allowance {
            return Err(super::super::layout::capacity(
                "分页精确分配",
                required,
                allowance,
            ));
        }
        self.vertices
            .try_reserve_exact(counts[0])
            .map_err(|_| invalid())?;
        if self.capacity_bytes() > allowance {
            return Err(invalid());
        }
        // 每一步都用已得到的真实capacity，加尚待分配项预检，不能只事后止损。
        let index_bytes = (counts[1] as u64).checked_mul(4).ok_or_else(invalid)?;
        let map_bytes = if self.source_vertices.is_some() {
            (counts[0] as u64).checked_mul(4).ok_or_else(invalid)?
        } else {
            0
        };
        if self
            .capacity_bytes()
            .checked_add(index_bytes)
            .and_then(|n| n.checked_add(map_bytes))
            .is_none_or(|n| n > allowance)
        {
            return Err(invalid());
        }
        self.indices
            .try_reserve_exact(counts[1])
            .map_err(|_| invalid())?;
        if self.capacity_bytes() > allowance {
            return Err(invalid());
        }
        if self
            .capacity_bytes()
            .checked_add(map_bytes)
            .is_none_or(|n| n > allowance)
        {
            return Err(invalid());
        }
        if let Some(s) = &mut self.source_vertices {
            s.try_reserve_exact(counts[0]).map_err(|_| invalid())?;
        }
        if self.capacity_bytes() > allowance {
            return Err(invalid());
        }
        self.exact = Some(counts);
        Ok(())
    }
}
