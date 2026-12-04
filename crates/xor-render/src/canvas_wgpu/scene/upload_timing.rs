//! 独立查询实际上传跨度；不把Copy遗漏在Cook时间中，也不等待GPU回读。
use super::SceneRenderer;
use crate::{
    canvas_wgpu::{WgpuCanvasTarget, uploads::FrameUploads},
    production::GpuUploadWork,
};

impl SceneRenderer {
    /// 联合纯计划和首次暂存准入后，真实replay之前开始查询。
    pub(in crate::canvas_wgpu) fn begin_upload_timing(
        &mut self,
        target: &mut WgpuCanvasTarget<'_>,
    ) {
        self.upload_timing_index = self
            .upload_timing_index
            .checked_add(1)
            .expect("上传跨度编号耗尽");
        // 先公布已分配上界；后续无查询槽/取消/无视图也不能把编号当GPU完成。
        self.diagnostics.upload_index = Some(self.upload_timing_index);
        self.upload_gpu_timer.begin_frame(
            target.device,
            target.queue,
            target.encoder,
            self.upload_timing_index,
            &[],
        );
        self.diagnostics.upload_gpu_samples = self.upload_gpu_timer.take_samples();
        self.diagnostics.upload_gpu_timing_coverage = self.upload_gpu_timer.coverage();
    }

    /// 本查询止于场景渲染Pass之前；后续相机/后处理uniform不含在该跨度。
    pub(in crate::canvas_wgpu) fn end_upload_timing(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &FrameUploads<'_>,
        frame_accepted: bool,
        has_renderable_views: bool,
    ) {
        let (source_new_bytes, parameters_new_bytes) = self.environment.frame_copy_bytes();
        let replay = uploads.environment_replay_snapshot();
        self.upload_gpu_timer.set_upload_work(GpuUploadWork {
            upload_index: self.upload_timing_index,
            render_frame_index: self.diagnostics.frame_index + 1,
            frame_accepted,
            has_renderable_views,
            environment_copy_classified: self.bounded_environment_updates(),
            new_bytes: uploads.bytes,
            replayed_bytes: uploads.replayed_bytes,
            new_copy_commands: uploads.copy_commands,
            replayed_copy_commands: uploads.replayed_commands,
            scatter_dispatches: uploads.scatter_dispatches + uploads.replayed_scatter_dispatches,
            environment_source_new_bytes: if frame_accepted { source_new_bytes } else { 0 },
            environment_source_replayed_bytes: replay.source_bytes,
            environment_parameters_new_bytes: if frame_accepted {
                parameters_new_bytes
            } else {
                0
            },
            environment_parameters_replayed_bytes: replay.parameters_bytes,
        });
        self.upload_gpu_timer.end_frame(encoder);
        self.diagnostics.upload_gpu_timing_coverage = self.upload_gpu_timer.coverage();
    }
}
