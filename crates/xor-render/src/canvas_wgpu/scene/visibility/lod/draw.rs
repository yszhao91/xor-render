//! 原可见source VS入口与20B indexed-indirect参数消费；不把candidate当ObjectRef索引。
use super::LodVisibility;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::draw_count::{
        AdmittedDrawCountPlan, DrawCountProgram, DrawCountRoute, DrawCountSourceKind, GpuDrawCount,
    },
    uploads::FrameUploads,
};
use crate::production::RenderWorkStats;
use std::sync::Arc;

impl LodVisibility {
    /// Count费用沿原LOD账本；先原目录commit，再安装同Args版本的获准资源。
    pub(in crate::canvas_wgpu::scene) fn install_draw_count(
        &mut self,
        program: Arc<DrawCountProgram>,
        plan: AdmittedDrawCountPlan,
    ) {
        assert_eq!(plan.source_kind, DrawCountSourceKind::Lod);
        assert_eq!(plan.catalog.bin_count, self.layout.bin_count);
        assert!(self.layout.index_mode.global_first_instance());
        self.draw_count = Some(GpuDrawCount::create(
            program,
            &self.args,
            &self.leases[5],
            plan,
        ));
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count_args(&self) -> (&wgpu::Buffer, &ResourceLease) {
        (&self.args, &self.leases[5])
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count(&self) -> Option<&GpuDrawCount> {
        self.draw_count.as_ref()
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count_run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        route: DrawCountRoute,
        ordinal: usize,
        uploads: &mut FrameUploads<'_>,
    ) -> Option<RenderWorkStats> {
        let count = self.draw_count.as_ref()?;
        uploads.retain_frame_resource(self.leases[4].clone());
        uploads.retain_frame_resource(self.leases[6].clone());
        pass.set_bind_group(3, &self.draw_bindings, &[0]);
        let mut work = count.draw_run(pass, view, route, ordinal, uploads);
        work.resource_bind_calls += 1;
        Some(work)
    }

    /// 目录/PSO的地址模式构造时固定；直接/CAD回退不会改写该目录。
    pub(in crate::canvas_wgpu::scene) fn index_mode(&self) -> super::super::IndirectIndexMode {
        self.layout.index_mode
    }

    pub(in crate::canvas_wgpu::scene) fn candidate_count(&self) -> u32 {
        self.layout.candidate_count
    }

    pub(in crate::canvas_wgpu::scene) fn bin_count(&self) -> u32 {
        self.layout.bin_count
    }

    /// root按这个原batch选材质/镜像/双面PSO，再绘实际粗层tri或edge。
    pub(in crate::canvas_wgpu::scene) fn base_batch(&self, bin: usize) -> u32 {
        self.base_batches[bin]
    }

    pub(in crate::canvas_wgpu::scene) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bin: usize,
        edges: bool,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        self.retain_draw_resources(uploads);
        let slot = view as u64 * u64::from(self.layout.bin_count) + bin as u64;
        pass.set_bind_group(
            3,
            &self.draw_bindings,
            &[self.layout.index_mode.base_offset(slot, self.layout.stride)],
        );
        let args = view as u64 * u64::from(self.layout.bin_count) * 2
            + bin as u64
            + u64::from(edges) * u64::from(self.layout.bin_count);
        pass.draw_indexed_indirect(&self.args, args * 20);
    }

    /// 冷run保证相邻LOD bin使用相同实际光栅状态；可跨level而不能跨原材质/PSO。
    pub(in crate::canvas_wgpu::scene) fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bins: std::ops::Range<u32>,
        edges: bool,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
    ) {
        let Some((offset, count)) =
            self.layout
                .index_mode
                .indirect_range(view, bins, self.layout.bin_count, edges)
        else {
            return;
        };
        self.retain_draw_resources(uploads);
        pass.set_bind_group(3, &self.draw_bindings, &[0]);
        pass.multi_draw_indexed_indirect(&self.args, offset, count);
    }

    fn retain_draw_resources(&self, uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>) {
        // 可见refs、indirect参数与group里的bases均由实际光栅命令读取。
        for index in [4, 5, 6] {
            uploads.retain_frame_resource(self.leases[index].clone());
        }
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_outputs(&self) -> [&wgpu::Buffer; 3] {
        [&self.selected, &self.visible, &self.args]
    }
}
