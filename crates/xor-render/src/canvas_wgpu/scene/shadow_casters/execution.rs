//! 实际独立Count/多级Scan/Scatter/Args；顺序family共用scratch，其他输出互不重叠。
use super::*;
use crate::canvas_wgpu::{scene::instance_buffers::InstanceBuffers, uploads::FrameUploads};
use crate::production::RenderWorkStats;

impl GpuShadowCasters {
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        _device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        instances: &InstanceBuffers,
        routes: &[ShadowCasterRouteInput],
    ) -> RenderWorkStats {
        self.validate_routes(routes);
        let mut active = routes
            .iter()
            .filter(|r| r.selection != super::super::shadow_pass::Selection::Cached)
            .peekable();
        if active.peek().is_none() {
            return Default::default();
        }
        let (bindings, input_leases) = self.bindings(instances);
        for l in input_leases.iter() {
            uploads.retain_frame_resource(l.clone());
        }
        for index in [PARAMS, CATALOG, STAGES, SCRATCH, VISIBLE, ARGS] {
            uploads.retain_frame_resource(self.leases[index].clone());
        }
        let limit = self.program.dispatch_limit;
        let mut work = RenderWorkStats::default();
        for family in active {
            work.visibility_candidates += u64::from(self.candidates);
            let route = self.route_slot(family.key);
            self.dispatch(
                encoder,
                &bindings,
                &self.program.compute.cull,
                self.candidates,
                route,
                0,
                limit,
                &mut work,
            );
            for level in 1..self.scan.count {
                self.dispatch(
                    encoder,
                    &bindings,
                    &self.program.compute.scan,
                    self.scan.levels[level][1],
                    route,
                    level as u32,
                    limit,
                    &mut work,
                );
            }
            self.dispatch(
                encoder,
                &bindings,
                &self.program.compute.scatter,
                self.candidates,
                route,
                0,
                limit,
                &mut work,
            );
            self.dispatch(
                encoder,
                &bindings,
                &self.program.compute.arguments,
                self.bins,
                route,
                0,
                limit,
                &mut work,
            );
        }
        work
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        bindings: &wgpu::BindGroup,
        pipeline: &wgpu::ComputePipeline,
        items: u32,
        family: u32,
        level: u32,
        limit: u32,
        work: &mut RenderWorkStats,
    ) {
        let groups = items.div_ceil(64);
        let x = groups.min(limit).max(1);
        let y = groups.div_ceil(x).max(1);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor independent shadow caster phase"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(
            0,
            bindings,
            &[
                (u64::from(family) * self.stride) as u32,
                (u64::from(level) * self.stride) as u32,
            ],
        );
        pass.dispatch_workgroups(x, y, 1);
        work.compute_dispatches += 1;
        work.pipeline_bind_calls += 1;
        work.resource_bind_calls += 1;
    }
}
