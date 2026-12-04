//! 真实维护候选/帧目录保留费用，不从节点数推导收益。
use super::super::super::GpuVisibility;
impl GpuVisibility {
    pub(in crate::canvas_wgpu::scene::visibility) fn maintenance_bytes(&self) -> u64 {
        self.maintenance.job.as_ref().map_or(0, |j| {
            j.cpu_lease.bytes() + j.scratch_lease.bytes() + j.gpu_lease.bytes()
        }) + self
            .scene
            .as_ref()
            .and_then(|s| s.hierarchy.as_ref())
            .and_then(|h| h.cpu_lease.as_ref())
            .map_or(0, |p| p.bytes())
            + self.spatial_frame.as_ref().map_or(0, |p| p.lease.bytes())
    }
}

impl crate::canvas_wgpu::scene::SceneRenderer {
    /// NoRender只清本次新增工作事实，旧全局work及原refit历史保持原语义。
    pub(in crate::canvas_wgpu::scene) fn observe_spatial_no_render(&mut self) {
        let pending = self.visibility.as_ref().is_some_and(|v| {
            v.maintenance.job.is_some()
                || v.scene
                    .as_ref()
                    .and_then(|s| s.hierarchy.as_ref())
                    .is_some_and(|h| h.warmup.is_some())
        });
        let s = &mut self.diagnostics.spatial;
        s.maintenance_work_items = 0;
        s.maintenance_pending = pending;
        s.maintenance_published = false;
        s.maintenance_budget_deferred = false;
        s.coarse_roots_tested = 0;
        s.coarse_roots_rejected = 0;
        s.coarse_frame_copy_bytes = 0;
    }
}
