//! 成功执行后的实际资源和上传事实；同原帧调用归属。
use super::*;

impl SceneRenderer {
    pub(super) fn finish_frame_diagnostics(
        &mut self,
        uploads: &mut FrameUploads<'_>,
        pass_timings: Vec<CpuPassTiming>,
        started: Instant,
        environment_bindings_created: u32,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let materials = self.materials.as_ref().expect("材质缓存已经创建");
        let resident_textures = materials.resident_texture_count();
        let rejected_textures = materials.rejected_texture_count();
        let resident_materials = materials.resident_material_count();
        let rejected_materials = self.material_library.issues().len() as u32;
        self.gpu_timer.end_frame(encoder);
        self.update_diagnostics(
            pass_timings,
            ResidentResourceStats {
                textures: resident_textures,
                rejected_textures,
                materials: resident_materials,
                rejected_materials,
            },
            started.elapsed().as_micros() as u64,
        );
        self.diagnostics.gpu_timing = self.gpu_timer.status();
        self.diagnostics.local_shadows = self.local_shadows.diagnostics();
        self.diagnostics.particles = self.particles.diagnostics();
        self.diagnostics.environment = self.environment.stats();
        self.diagnostics.environment.bindings_created = environment_bindings_created;
        self.update_occlusion_diagnostics();
        self.diagnostics.gpu_samples = self.gpu_timer.take_samples();
        self.diagnostics.gpu_timing_coverage = self.gpu_timer.coverage();
        self.diagnostics.frame_upload_bytes = uploads.bytes;
        self.diagnostics.frame_upload_copy_commands = uploads.copy_commands;
        self.diagnostics.upload_scatter_dispatches = uploads.scatter_dispatches;
        self.diagnostics.upload_scatter_written_bytes = uploads.scatter_written_bytes;
        self.diagnostics.upload_scatter_capacity_bytes = uploads.scatter_capacity();
        self.diagnostics.replayed_upload_scatter_dispatches = uploads.replayed_scatter_dispatches;
        self.diagnostics.frame_staging_capacity_bytes = uploads.capacity();
        self.diagnostics.upload_pool_reserved_bytes = uploads.reserved();
        self.diagnostics.replayed_upload_bytes = uploads.replayed_bytes;
        self.diagnostics.replayed_upload_copy_commands = uploads.replayed_commands;
    }
}
