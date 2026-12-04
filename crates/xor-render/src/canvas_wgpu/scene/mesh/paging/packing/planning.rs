//! 页计划和重播共用父级完整图元循环；计划不存顶点/索引副本。
use super::*;

impl<'a> GeometryPacker<'a> {
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn planner(
        vertices: &'a [SceneVertex],
        indices: &'a [u32],
        bytes: u64,
        limit: u64,
        track: bool,
        source_plan_bytes: u64,
    ) -> Result<Self, CanvasRenderError> {
        let allowance = limit
            .checked_sub(source_plan_bytes)
            .ok_or_else(|| super::super::layout::invalid("分页来源计划超过额度"))?;
        let mut result = Self::new(vertices, indices, bytes, allowance, track)?;
        result.prepare_limit_bytes = limit;
        result.planning = true;
        result.plan_bytes = source_plan_bytes;
        result.used_bytes = result
            .used_bytes
            .checked_add(source_plan_bytes)
            .ok_or_else(|| super::super::layout::invalid("页计划联合容量溢出"))?;
        if result.used_bytes > limit {
            return Err(super::super::layout::capacity(
                "页计划与索引临时表",
                result.used_bytes,
                limit,
            ));
        }
        result.current.set_planning();
        Ok(result)
    }
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn exact(
        vertices: &'a [SceneVertex],
        indices: &'a [u32],
        bytes: u64,
        limit: u64,
        track: bool,
        pages: &'a [[usize; 2]],
        plan_bytes: u64,
    ) -> Result<Self, CanvasRenderError> {
        let descriptor_bytes = (pages.len() as u64)
            .checked_mul(std::mem::size_of::<GeometryCpuPage>() as u64)
            .ok_or_else(|| super::super::layout::invalid("分页描述目录费用溢出"))?;
        let metadata = plan_bytes
            .checked_add(descriptor_bytes)
            .ok_or_else(|| super::super::layout::invalid("分页联合目录费用溢出"))?;
        let allowance = limit
            .checked_sub(metadata)
            .ok_or_else(|| super::super::layout::invalid("分页目录超过额度"))?;
        let mut result = Self::new(vertices, indices, bytes, allowance, track)?;
        result.prepare_limit_bytes = limit;
        result.expected = Some(pages);
        result.plan_bytes = plan_bytes;
        result
            .pages
            .try_reserve_exact(pages.len())
            .map_err(|_| super::super::layout::invalid("分页描述目录分配失败"))?;
        result.directory_bytes =
            result.pages.capacity() as u64 * std::mem::size_of::<GeometryCpuPage>() as u64;
        result.used_bytes = result
            .used_bytes
            .checked_add(result.plan_bytes)
            .and_then(|n| n.checked_add(result.directory_bytes))
            .ok_or_else(|| super::super::layout::invalid("页计划联合容量溢出"))?;
        if result.used_bytes > limit {
            return Err(super::super::layout::capacity(
                "分页描述目录与scratch",
                result.used_bytes,
                limit,
            ));
        }
        result.reserve_next()?;
        Ok(result)
    }
    pub(super) fn page_count(&self) -> usize {
        if self.planning {
            self.plans.len()
        } else {
            self.pages.len()
        }
    }
    fn reserve_next(&mut self) -> Result<(), CanvasRenderError> {
        let Some(counts) = self.expected.and_then(|p| p.get(self.pages.len())).copied() else {
            return Ok(());
        };
        if counts[0] > self.layout.vertices || counts[1] > self.layout.indices {
            return Err(super::super::layout::invalid("精确页计划越过原页地址域"));
        }
        let fixed = self
            .physical_bytes
            .checked_add(self.current.scratch_bytes())
            .and_then(|n| n.checked_add(self.plan_bytes))
            .and_then(|n| n.checked_add(self.directory_bytes))
            .ok_or_else(|| super::super::layout::invalid("分页精确峰值溢出"))?;
        let allowance = self.prepare_limit_bytes.checked_sub(fixed).ok_or_else(|| {
            super::super::layout::capacity("分页固定联合容量", fixed, self.prepare_limit_bytes)
        })?;
        self.current.reserve_page(counts, allowance)
    }
    pub(super) fn commit_page(&mut self, final_page: bool) -> Result<(), CanvasRenderError> {
        u32::try_from(
            self.page_count()
                .checked_add(1)
                .ok_or_else(|| super::super::layout::invalid("分页目录算术溢出"))?,
        )
        .map_err(|_| super::super::layout::invalid("分页目录超过u32地址域"))?;
        if self.planning {
            let stride = std::mem::size_of::<[usize; 2]>() as u64;
            let old = self.plans.capacity() as u64 * stride;
            let next = (self.plans.len() as u64 + 1)
                .checked_mul(stride)
                .ok_or_else(|| super::super::layout::invalid("页计划目录溢出"))?;
            // reserve_exact可能搬迁目录：旧目录和新目录同时计入，不忽略过渡峰。
            let transient = self
                .used_bytes
                .checked_add(old)
                .and_then(|n| n.checked_add(next))
                .ok_or_else(|| super::super::layout::invalid("页计划过渡峰值溢出"))?;
            if transient > self.prepare_limit_bytes {
                return Err(super::super::layout::capacity(
                    "页计划分配过渡峰值",
                    transient,
                    self.prepare_limit_bytes,
                ));
            }
            self.plans
                .try_reserve_exact(1)
                .map_err(|_| super::super::layout::invalid("页计划目录分配失败"))?;
            let actual = self.plans.capacity() as u64 * stride;
            if self
                .used_bytes
                .checked_add(actual)
                .is_none_or(|n| n > self.prepare_limit_bytes)
            {
                return Err(super::super::layout::invalid("页计划实际容量超过联合门"));
            }
            self.plans.push(self.current.counts());
            self.current.take_page();
        } else {
            if self.expected.is_some() && self.pages.len() == self.pages.capacity() {
                return Err(super::super::layout::invalid(
                    "分页描述目录禁止重播隐式扩容",
                ));
            }
            if self
                .expected
                .is_some_and(|p| p.get(self.pages.len()).copied() != Some(self.current.counts()))
            {
                return Err(super::super::layout::invalid(
                    "分页重播元素数与原计划不一致",
                ));
            }
            self.physical_bytes = self
                .physical_bytes
                .checked_add(self.current.capacity_bytes())
                .ok_or_else(|| super::super::layout::invalid("分页实际容量溢出"))?;
            self.pages.push(self.current.take_page());
            if !final_page {
                if self.expected.is_some_and(|p| self.pages.len() >= p.len()) {
                    return Err(super::super::layout::invalid("分页重播产生计划外页面"));
                }
                self.reserve_next()?;
            }
        }
        Ok(())
    }
    pub(in crate::canvas_wgpu::scene::mesh::paging) fn finish_plan(
        mut self,
        has_bins: bool,
    ) -> Result<Vec<[usize; 2]>, CanvasRenderError> {
        if self.current.counts()[1] != 0 || has_bins && self.plans.is_empty() {
            self.commit_page(true)?;
        }
        Ok(self.plans)
    }
}
