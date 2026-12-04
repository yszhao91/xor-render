//! 按实际active view顺序复用独立scratch；每phase结束后才能读其全局扫描结果。
use super::GpuDrawCount;
use crate::canvas_wgpu::{scene::gpu_timing::GpuFrameTimer, uploads::FrameUploads};
use crate::production::{GpuKernelPhase, RenderWorkStats};

impl GpuDrawCount {
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        view: u32,
        mut timer: Option<&mut GpuFrameTimer>,
    ) -> RenderWorkStats {
        assert!(view < 16);
        // 包含原Args的Read与所有真实compute输入/输出；Copy日志与纯Read保持分离。
        uploads.retain_frame_resource(self.source_lease.clone());
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
        let mut work = RenderWorkStats::default();
        self.phase(
            encoder,
            view,
            0,
            &self.program.classify,
            self.catalog.command_count,
            GpuKernelPhase::DrawCountClassify,
            &mut timer,
            &mut work,
        );
        for level in 1..self.layout.scan.count {
            self.phase(
                encoder,
                view,
                level as u32,
                &self.program.scan,
                self.layout.scan.levels[level][1],
                GpuKernelPhase::DrawCountScanLevels,
                &mut timer,
                &mut work,
            );
        }
        self.phase(
            encoder,
            view,
            0,
            &self.program.scatter,
            self.catalog.command_count,
            GpuKernelPhase::DrawCountScatter,
            &mut timer,
            &mut work,
        );
        work
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "私有phase同时携实际PSO、view与计时归属，不创建热路径任务对象"
    )]
    fn phase(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: u32,
        level: u32,
        pipeline: &wgpu::ComputePipeline,
        items: u32,
        phase: GpuKernelPhase,
        timer: &mut Option<&mut GpuFrameTimer>,
        work: &mut RenderWorkStats,
    ) {
        let query = timer
            .as_deref_mut()
            .and_then(|timer| timer.begin_kernel(encoder, phase, view, level));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Xor stable GPU draw-count phase"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(
                0,
                &self.bindings,
                &[
                    (u64::from(view) * self.layout.params_stride) as u32,
                    (u64::from(level) * self.layout.scan_stage_stride) as u32,
                ],
            );
            let groups = items.div_ceil(64);
            let x = groups.min(self.program.dispatch_limit).max(1);
            pass.dispatch_workgroups(x, groups.div_ceil(x).max(1), 1);
        }
        if let Some(timer) = timer.as_deref() {
            timer.end_kernel(encoder, query);
        }
        work.compute_dispatches += 1;
        work.pipeline_bind_calls += 1;
        work.resource_bind_calls += 1;
    }
}
