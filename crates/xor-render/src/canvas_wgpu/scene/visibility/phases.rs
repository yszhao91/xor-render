//! 实际分派与 kernel 计时；单组可共享屏障，跨组依赖仍分开编码。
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
        let fused = self.compute.fuse_small
            && scene.hierarchy.is_none()
            && query.is_none()
            && fits_group(scene.candidates, scene.bins);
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
                if fused {
                    GpuKernelPhase::CullScatterArguments
                } else {
                    GpuKernelPhase::CullScan
                },
            ));
            (
                &self.compute.scan,
                &self.compute.scatter,
                &self.compute.arguments,
            )
        };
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
        if !fused {
            for level in 1..scene.scan.count {
                phases.push((
                    scan,
                    scene.scan.levels[level][1],
                    level,
                    GpuKernelPhase::ScanLevels,
                ));
            }
            phases.push((scatter, scene.candidates, 0, GpuKernelPhase::ScatterVisible));
            phases.push((
                depth_args.unwrap_or(arguments),
                // 同一 dispatch 的尾部工作组仅访问已经散射完成的 visible，不依赖同阶段的 args。
                if !scene.order_instances.is_empty() {
                    (scene.bins.div_ceil(64) + scene.order_instances.len() as u32) * 64
                } else {
                    scene.bins
                },
                0,
                GpuKernelPhase::WriteArguments,
            ));
        }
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

// 线性可见性入口提前排除了空目录，两个上限必须同时满足。
fn fits_group(candidates: u32, bins: u32) -> bool {
    (1..=64).contains(&candidates) && (1..=64).contains(&bins)
}

#[test]
fn fusion_never_crosses_a_workgroup() {
    assert!(fits_group(1, 1) && fits_group(64, 64) && fits_group(64, 1));
    assert!(!fits_group(65, 1) && !fits_group(1, 65) && !fits_group(0, 1));
}
