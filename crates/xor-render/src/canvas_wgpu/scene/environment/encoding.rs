//! 每次实际编码都保留全部依赖；只有宿主真正提交后的完成回调发布Ready。
use super::{recipes::RecipeKind, state::EnvironmentState};
use crate::{
    canvas_wgpu::{scene::gpu_timing::GpuFrameTimer, uploads::FrameUploads},
    production::GpuKernelPhase,
};
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct EnvironmentCookExecution {
    pub recipe_count: u32,
    pub pipeline_bind_calls: u32,
    pub evaluation_count: u64,
    pub dfg_cooked: bool,
}

impl EnvironmentState {
    /// Ready快照已在plan固定，本方法不再次读取回调状态或临时改变recipe。
    pub(in crate::canvas_wgpu::scene) fn encode_cook(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        timer: Option<&mut GpuFrameTimer>,
    ) -> super::EnvironmentCookExecution {
        let Some(scratch) = &self.scheduled_cook else {
            return Default::default();
        };
        let (version, start, end) = if let Some(range) = &self.scheduled_range {
            (&range.version, range.start, range.end)
        } else {
            (
                &self.hdr.as_ref().expect("Immediate Cook持当前版本").version,
                0,
                scratch.bound_recipes.len(),
            )
        };
        debug_assert_eq!(scratch.binding_creation.mode, version.binding_reuse);
        debug_assert!(scratch.binding_creation.created_groups > 0);
        uploads.retain_environment_cook_program(scratch.pipelines.clone());
        if self.scheduled_range.is_some() {
            self.retain_bounded_cook(scratch, uploads);
        } else {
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
                // Compute读写属于本帧依赖，不随上传journal继承；真实panoramaCopy已另行升级。
                uploads.retain_frame_resource(lease.clone());
            }
        }
        let execution = encode_recipe_range(encoder, scratch, start..end, timer);
        if let Some(range) = &self.scheduled_range {
            let guard = range.token.begin();
            encoder.on_submitted_work_done(move || {
                guard.completed();
                drop(guard);
            });
            if range.repeated {
                self.stream.repeated_cooks.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            let completion = version.completion.clone();
            let dfg = scratch
                .plan
                .dfg_required
                .then(|| version.dfg.completion.clone());
            encoder.on_submitted_work_done(move || {
                if let Some(dfg) = dfg {
                    dfg.completed();
                }
                completion.completed();
            });
        }
        version.encoded_cooks.fetch_add(1, Ordering::Relaxed);
        execution
    }
}

/// 环境阶段不表示场景视图或扫描层，查询元数据的这两个索引固定为0。
fn kernel_phase(kind: RecipeKind) -> GpuKernelPhase {
    match kind {
        RecipeKind::Convert => GpuKernelPhase::EnvironmentConvert,
        RecipeKind::Mips => GpuKernelPhase::EnvironmentMips,
        RecipeKind::Projection => GpuKernelPhase::EnvironmentProjection,
        RecipeKind::Diffuse => GpuKernelPhase::EnvironmentDiffuse,
        RecipeKind::Prefilter => GpuKernelPhase::EnvironmentPrefilter,
        RecipeKind::Dfg => GpuKernelPhase::EnvironmentDfg,
    }
}

/// global与两个局部源共享同一真实PSO/slab，调用者分别持自己的完成回执。
pub(super) fn encode_recipe_range(
    encoder: &mut wgpu::CommandEncoder,
    scratch: &super::cache::CookScratch,
    range: std::ops::Range<usize>,
    mut timer: Option<&mut GpuFrameTimer>,
) -> EnvironmentCookExecution {
    let start = range.start;
    let end = range.end;
    let mut index = start;
    let mut pipeline_bind_calls = 0;
    while index < end {
        let kind = scratch.bound_recipes[index].recipe.kind;
        let next = (index + 1..end)
            .find(|&next| scratch.bound_recipes[next].recipe.kind != kind)
            .unwrap_or(end);
        let stage_query = timer
            .as_deref_mut()
            .and_then(|timer| timer.reserve_kernel(kernel_phase(kind), 0, 0));
        let timestamp_writes = timer
            .as_deref()
            .and_then(|timer| timer.compute_pass_timestamps(stage_query, true, true));
        // WebGPU的Compute usage scope按dispatch划分；wgpu为原有依赖生成真实barrier。
        // 同类有序dispatch共用Pass，保留每次独立mip视图、绝对参数offset和原评估。
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(kind.label()),
            timestamp_writes,
        });
        pass.set_pipeline(scratch.pipelines.get(kind));
        pipeline_bind_calls += 1;
        for bound in &scratch.bound_recipes[index..next] {
            pass.set_bind_group(0, &bound.bind_group, &[bound.parameter_offset]);
            let [x, y, z] = bound.recipe.groups;
            pass.dispatch_workgroups(x, y, z);
        }
        index = next;
    }
    let evaluation_count = scratch.bound_recipes[start..end]
        .iter()
        .map(|bound| bound.recipe.evaluations)
        .sum();
    EnvironmentCookExecution {
        recipe_count: (end - start) as u32,
        pipeline_bind_calls,
        evaluation_count,
        dfg_cooked: scratch.bound_recipes[start..end]
            .iter()
            .any(|recipe| recipe.recipe.kind == RecipeKind::Dfg),
    }
}
