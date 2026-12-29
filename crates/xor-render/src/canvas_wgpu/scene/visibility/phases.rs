//! 实际分派与 kernel 计时；每阶段独立 pass，禁止用局部屏障代替设备依赖。
use super::{GpuVisibility, VisibilityScene};
use crate::canvas_wgpu::scene::gpu_timing::GpuFrameTimer;
use crate::production::{GpuKernelPhase, RenderWorkStats};

impl GpuVisibility {
    #[expect(
        clippy::too_many_arguments,
        reason = "真实可见性阶段与同版可选HZB绑定不能隐式借全局状态"
    )]
    pub(super) fn encode_phases(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        bindings: &wgpu::BindGroup,
        scene: &VisibilityScene,
        view: u32,
        limit: u32,
        timer: &mut Option<&mut GpuFrameTimer>,
        query: Option<(
            &super::super::occlusion_consumer::OcclusionQueryBinding,
            &super::super::occlusion_consumer::OcclusionQueryPrograms,
        )>,
    ) -> RenderWorkStats {
        let mut phases = Vec::new();
        let (scan, scatter, arguments) = if let Some(hierarchy) = &scene.hierarchy {
            let pipelines = self.hierarchy_compute.as_ref().expect("空间设备管线");
            let timestamp = timer.as_deref_mut().and_then(|timer| {
                timer.begin_kernel(encoder, GpuKernelPhase::ClearSpatialFlags, view, 0)
            });
            encoder.clear_buffer(&scene.scratch, 0, Some(u64::from(scene.candidates) * 4));
            // CPU未选根不会写访问统计；本帧先清实际view行，禁止回读陈旧counter。
            if self.spatial_frame.is_some() {
                let bytes = u64::from(hierarchy.roots()) * 16;
                encoder.clear_buffer(
                    &scene.scratch,
                    scene.scan.bytes + u64::from(view) * bytes,
                    Some(bytes),
                );
            }
            if let Some(timer) = timer.as_deref() {
                timer.end_kernel(encoder, timestamp);
            }
            phases.push((
                query
                    .and_then(|(_, p)| p.spatial.as_ref())
                    .unwrap_or(&pipelines.traverse),
                self.spatial_frame
                    .as_ref()
                    .filter(|f| f.source.same_allocation(&hierarchy.lease))
                    .map_or(hierarchy.roots(), |f| f.counts[view as usize]),
                0,
                GpuKernelPhase::TraverseHierarchy,
            ));
            phases.push((
                &pipelines.scan_flags,
                scene.candidates,
                0,
                GpuKernelPhase::ScanFlags,
            ));
            (&pipelines.scan, &pipelines.scatter, &pipelines.arguments)
        } else {
            phases.push((
                query.map_or(&self.compute.cull, |(_, p)| &p.flat),
                scene.candidates,
                0,
                GpuKernelPhase::CullScan,
            ));
            (
                &self.compute.scan,
                &self.compute.scatter,
                &self.compute.arguments,
            )
        };
        for level in 1..scene.scan.count {
            phases.push((
                scan,
                scene.scan.levels[level][1],
                level,
                GpuKernelPhase::ScanLevels,
            ));
        }
        phases.push((scatter, scene.candidates, 0, GpuKernelPhase::ScatterVisible));
        // 只有 GlobalFirstInstance 可产生分簇尾区。无分簇时继续使用不绑定 Hi-Z 的原参数管线。
        let depth_args =
            query
                .filter(|_| !scene.depth_runs.is_empty())
                .and_then(|(_, programs)| {
                    if scene.hierarchy.is_some() {
                        programs.spatial_args.as_ref()
                    } else {
                        Some(&programs.cluster_args)
                    }
                });
        phases.push((
            depth_args.unwrap_or(arguments),
            scene.bins,
            0,
            GpuKernelPhase::WriteArguments,
        ));
        let mut work = RenderWorkStats::default();
        for (pipeline, items, level, phase) in phases {
            let reads_depth = matches!(
                phase,
                GpuKernelPhase::CullScan | GpuKernelPhase::TraverseHierarchy
            ) || (phase == GpuKernelPhase::WriteArguments
                && depth_args.is_some());
            let timestamp = timer
                .as_deref_mut()
                .and_then(|timer| timer.begin_kernel(encoder, phase, view, level as u32));
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Xor GPU visibility phase"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(
                    0,
                    bindings,
                    &[
                        (u64::from(view) * self.uniform_stride) as u32,
                        (level as u64 * self.uniform_stride) as u32,
                    ],
                );
                if let Some((binding, _)) = query.filter(|_| reads_depth) {
                    pass.set_bind_group(1, &binding.group, &[]);
                }
                let (x, y) = super::execution::dispatch(items, limit);
                pass.dispatch_workgroups(x, y, 1);
            }
            if let Some(timer) = timer.as_deref() {
                timer.end_kernel(encoder, timestamp);
            }
            work.compute_dispatches += 1;
            work.pipeline_bind_calls += 1;
            work.resource_bind_calls += 1 + u32::from(query.is_some() && reads_depth);
        }
        work.visibility_candidates = u64::from(scene.candidates);
        work
    }
}
