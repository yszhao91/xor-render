//! 本帧GPU父/细范围和Copy真实时间线，合法零时长upload仍保留。
use super::*;

pub(super) fn verify(
    diagnostics: &ProductionFrameDiagnostics,
    actual_batch: Option<&EnvironmentBatchGraphPlan>,
    samples: &[GpuFrameTiming],
    producer: bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut check = |ok: bool, message: &str| {
        if !ok {
            errors.push(message.to_owned());
        }
    };
    let env = &diagnostics.environment;
    let cpu: Vec<_> = diagnostics
        .cpu_pass_timings
        .iter()
        .map(|v| v.pass)
        .collect();
    check(samples.len() == 1, "必须取得唯一当前帧真实render查询");
    if let [sample] = samples {
        check(
            sample.frame_index == diagnostics.frame_index,
            "把其它帧样本当本帧",
        );
        check(
            sample.total_ms.is_finite() && sample.total_ms > 0.0,
            "render父总范围无效",
        );
        let queried: Vec<_> = sample.passes.iter().map(|v| v.pass).collect();
        check(queried == cpu, "开启3M1后丢失旧父Pass查询或顺序改变");
        for pass in &sample.passes {
            check(
                pass.duration_ms.is_finite()
                    && pass.duration_ms >= 0.0
                    && pass.duration_ms <= sample.total_ms,
                "实际父Pass不在render总范围内",
            );
        }
        for kernel in &sample.kernels {
            let parent = sample
                .passes
                .iter()
                .find(|p| p.pass == kernel.phase.parent_pass());
            check(
                parent.is_some_and(|p| {
                    kernel.duration_ms.is_finite()
                        && kernel.duration_ms >= 0.0
                        && kernel.duration_ms <= p.duration_ms
                }),
                "实际细查询不在自己的真实父范围内",
            );
        }
        for phase in [
            GpuKernelPhase::OcclusionSeedSelection,
            GpuKernelPhase::OcclusionDepth,
            GpuKernelPhase::OcclusionPyramid,
        ] {
            check(
                sample.kernels.iter().filter(|v| v.phase == phase).count() == usize::from(producer),
                "M1实际细查询缺失或重复",
            );
        }
        let environment_kernels = sample
            .kernels
            .iter()
            .filter(|v| v.phase.parent_pass() == ProductionPass::EnvironmentCook)
            .count();
        check(
            (environment_kernels > 0) == env.cook_required,
            "Cook细阶段查询归属丢失或Ready伪Cook",
        );
        check(
            sample
                .kernels
                .iter()
                .any(|v| v.phase == GpuKernelPhase::EnvironmentDfg)
                == env.dfg_cook_required,
            "Immediate/Bounded DFG原查询与复用事实不符",
        );
        if let Some(batch) = actual_batch {
            if env.cook_required {
                check(
                    sample.environment_batch.is_some_and(|t| {
                        t.batch_id == batch.batch_id
                            && t.generation == batch.candidate_generation
                            && t.device_epoch == batch.device_epoch
                            && t.recipe_end.checked_sub(t.recipe_start) == Some(env.recipe_count)
                    }),
                    "真实Cook查询绝对range/epoch/generation不是实际batch",
                );
            } else {
                check(
                    sample.environment_batch.is_none(),
                    "SourceCopy/Ready伪造Cook查询批次",
                );
            }
        }
    }
    errors
}

pub(super) fn uploads(
    diagnostics: &ProductionFrameDiagnostics,
    render: &[GpuFrameTiming],
    upload: &[GpuFrameTiming],
) -> Vec<String> {
    let mut errors = Vec::new();
    let ([r], [u]) = (render, upload) else {
        errors.push("实际render/upload唯一查询缺失".into());
        return errors;
    };
    let (Some(work), Some(rs), Some(us)) = (&u.upload_work, r.timestamp_span, u.timestamp_span)
    else {
        errors.push("实际上传工作或原时间戳span缺失".into());
        return errors;
    };
    if work.render_frame_index != diagnostics.frame_index
        || u.frame_index != work.upload_index
        || !work.frame_accepted
        || !work.has_renderable_views
        || rs.timeline_domain == 0
        || rs.timeline_domain != us.timeline_domain
        || rs.timestamp_period_ns.to_bits() != us.timestamp_period_ns.to_bits()
        || !rs.timestamp_period_ns.is_finite()
        || rs.timestamp_period_ns <= 0.0
        || us.begin_ticks > us.end_ticks
        || us.end_ticks > rs.begin_ticks
        || rs.begin_ticks >= rs.end_ticks
        || !u.total_ms.is_finite()
        || u.total_ms < 0.0
    {
        errors.push("实际Copy与render父范围必须同帧/同timeline且真实有序".into());
    }
    if let Some(progress) = &diagnostics.environment.update {
        if !work.environment_copy_classified
            || work.environment_source_new_bytes != progress.source_new_bytes
            || work.environment_source_replayed_bytes != progress.source_replayed_bytes
            || work.environment_parameters_new_bytes != progress.parameters_new_bytes
            || work.environment_parameters_replayed_bytes != progress.parameters_replayed_bytes
        {
            errors.push("Bounded实际分类Copy计数不是本帧ENV事实".into());
        }
    }
    errors
}
