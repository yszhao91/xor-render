//! 真实Compute编码与global共用原Cook PSO；每一批只由自身submitted回调完成。
use super::super::{
    EnvironmentCookExecution, state::EnvironmentState, streaming::types::BatchRange,
};
use crate::canvas_wgpu::{scene::gpu_timing::GpuFrameTimer, uploads::FrameUploads};
use std::sync::atomic::Ordering;

impl EnvironmentState {
    pub(in crate::canvas_wgpu::scene) fn encode_probe_cook(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        timer: Option<&mut GpuFrameTimer>,
    ) -> EnvironmentCookExecution {
        let Some(scheduled) = &self.probes.scheduled else {
            return Default::default();
        };
        let BatchRange::Recipes { start, end } = scheduled.range else {
            unreachable!();
        };
        let scratch = &scheduled.scratch;
        uploads.retain_environment_cook_program(scratch.pipelines.clone());
        for lease in [
            &scratch.panorama.lease,
            &scratch.source_cube.lease,
            &scratch.projection_radiance.lease,
            &scratch.projection_directions.lease,
            &scratch.slab.lease,
            &scratch.output_leases[0],
            &scratch.output_leases[1],
            &scratch.output_leases[2],
        ] {
            uploads.retain_frame_resource(lease.clone());
        }
        let execution =
            super::super::encoding::encode_recipe_range(encoder, scratch, start..end, timer);
        let guard = scheduled.token.begin();
        encoder.on_submitted_work_done(move || {
            guard.completed();
            drop(guard);
        });
        scheduled
            .version
            .encoded_cooks
            .fetch_add(1, Ordering::Relaxed);
        execution
    }
}
