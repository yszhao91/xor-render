//! global visible地址下消费连续兼容bin；不跨材质/PSO/几何或tri/edge边界。
use super::super::VisibilityScene;
use crate::canvas_wgpu::uploads::FrameUploads;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::draw_count::{
        AdmittedDrawCountPlan, DrawCountProgram, DrawCountRoute, DrawCountSourceKind, GpuDrawCount,
    },
};
use crate::production::RenderWorkStats;
use std::ops::Range;
use std::sync::Arc;

impl VisibilityScene {
    /// Scope前已完成原额度联合准入；安装只消费七份票据及同版实际source。
    pub(in crate::canvas_wgpu::scene) fn install_draw_count(
        &mut self,
        program: Arc<DrawCountProgram>,
        plan: AdmittedDrawCountPlan,
    ) {
        assert_eq!(plan.source_kind, DrawCountSourceKind::Visible);
        assert_eq!(plan.catalog.bin_count, self.bins);
        assert!(self.index_mode.global_first_instance());
        self.draw_count = Some(GpuDrawCount::create(
            program,
            &self.args,
            &self.leases.args,
            plan,
        ));
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count_args(&self) -> (&wgpu::Buffer, &ResourceLease) {
        (&self.args, &self.leases.args)
    }

    pub(in crate::canvas_wgpu::scene) fn draw_count(&self) -> Option<&GpuDrawCount> {
        self.draw_count.as_ref()
    }

    /// ordinal来自同版冷run目录；未获准Count时保留原fixed路径。
    pub(in crate::canvas_wgpu::scene) fn draw_count_run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        route: DrawCountRoute,
        ordinal: usize,
        uploads: &mut FrameUploads<'_>,
    ) -> Option<RenderWorkStats> {
        let count = self.draw_count.as_ref()?;
        uploads.retain_frame_resource(self.leases.visible.clone());
        uploads.retain_frame_resource(self.leases.bases.clone());
        pass.set_bind_group(3, &self.draw_bindings, &[0]);
        let mut work = count.draw_run(pass, view, route, ordinal, uploads);
        work.resource_bind_calls += 1;
        Some(work)
    }

    /// 调用方冷计划保证同一实际PSO/材质BG/VB/IB及view；零范围不发出调用或Read。
    pub(in crate::canvas_wgpu::scene) fn draw_range(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bins: Range<u32>,
        edges: bool,
        uploads: &mut FrameUploads<'_>,
    ) {
        let Some((offset, count)) = self.index_mode.indirect_range(view, bins, self.bins, edges)
        else {
            return;
        };
        // 三份实际draw分配沿用原owner票据；global零Uniform也必须活到命令结束。
        self.retain_draw_resources(uploads);
        pass.set_bind_group(3, &self.draw_bindings, &[0]);
        pass.multi_draw_indexed_indirect(&self.args, offset, count);
    }
}
