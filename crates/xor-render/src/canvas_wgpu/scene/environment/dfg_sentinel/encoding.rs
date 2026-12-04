//! 原计算通道形状；没有Copy日志，只有本encoder实际LUT/slab资源票据。
use super::DfgSubmissionSentinel;
use crate::{
    canvas_wgpu::{
        scene::{
            environment::{EnvironmentCookExecution, recipes::RecipeKind},
            gpu_timing::GpuFrameTimer,
        },
        uploads::FrameUploads,
    },
    production::GpuKernelPhase,
};
use std::ops::Range;

impl DfgSubmissionSentinel {
    pub(in crate::canvas_wgpu::scene) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        range: Range<usize>,
        mut timer: Option<&mut GpuFrameTimer>,
    ) -> EnvironmentCookExecution {
        assert!(matches!((range.start, range.end), (0, 2) | (0, 1) | (1, 2)));
        uploads.retain_frame_resource(self.output.lease.clone());
        uploads.retain_frame_resource(self.slab.lease.clone());
        let query = timer
            .as_deref_mut()
            .and_then(|t| t.reserve_kernel(GpuKernelPhase::EnvironmentDfg, 0, 0));
        let timestamp_writes = timer
            .as_deref()
            .and_then(|t| t.compute_pass_timestamps(query, true, true));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(RecipeKind::Dfg.label()),
            timestamp_writes,
        });
        pass.set_pipeline(self.pipelines.get(RecipeKind::Dfg));
        let mut evaluation_count = 0;
        for bound in &self.bound[range.clone()] {
            pass.set_bind_group(0, &bound.bind_group, &[bound.parameter_offset]);
            let groups = bound.recipe.groups;
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
            evaluation_count += bound.recipe.evaluations;
        }
        drop(pass);
        EnvironmentCookExecution {
            recipe_count: (range.end - range.start) as u32,
            pipeline_bind_calls: 1,
            evaluation_count,
            dfg_cooked: true,
        }
    }
}
