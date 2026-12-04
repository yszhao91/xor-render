//! 只读计划耗时随 owned 计划保存，真正 commit 后才发布持久诊断。
use super::SceneRenderer;
use crate::canvas_wgpu::scene::gpu_scene::TableUpload;

#[derive(Default)]
pub(super) struct DeltaPlanningTiming {
    pub(super) instance_cpu_ns: u64,
    pub(super) bounds_cpu_ns: u64,
    pub(super) material_cpu_ns: u64,
    pub(super) refit_cpu_ns: u64,
}

impl SceneRenderer {
    pub(super) fn record_delta_plan_timing(&mut self, timing: &DeltaPlanningTiming) {
        let stats = &mut self.pending_resource_updates.preparation;
        stats.delta_instance_plan_cpu_ns += timing.instance_cpu_ns;
        stats.delta_bounds_plan_cpu_ns += timing.bounds_cpu_ns;
        stats.delta_material_plan_cpu_ns += timing.material_cpu_ns;
    }

    pub(super) fn record_delta_material_upload(&mut self, upload: &TableUpload) {
        let stats = &mut self.pending_resource_updates;
        stats.instance_upload_bytes += upload.bytes;
        stats.instance_write_calls += upload.calls;
        stats.material_upload_bytes += upload.material_bytes;
        stats.material_write_calls += upload.material_calls;
        stats.material_copy_commands += upload.material_copy_commands;
        stats.material_copy_bytes += upload.material_copy_bytes;
        stats.buffer_reallocations += upload.reallocations;
    }
}
