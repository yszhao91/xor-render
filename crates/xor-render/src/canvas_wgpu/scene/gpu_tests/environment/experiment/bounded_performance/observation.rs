//! 两个实际query owner同时间线拼接，不能把相邻NoRender或异Device样本混入。
use super::super::sampling::Frame;
use crate::production::{GpuFrameTiming, GpuTimingCoverage, ProductionPass};

fn coverage_ok(c: GpuTimingCoverage) -> bool {
    c.map_failed_frames
        + c.invalid_results
        + c.slot_exhausted_frames
        + c.cancelled_frames
        + c.omitted_kernels
        == 0
}

pub(super) fn complete_gpu_span_ms(frame: &Frame) -> Option<f64> {
    let [render] = frame.gpu_samples.as_slice() else {
        return None;
    };
    let [upload] = frame.upload_gpu_samples.as_slice() else {
        return None;
    };
    joined_span_ms(render, upload, frame.diagnostics.frame_index)
}

/// 仅同真实render帧、获准上传、可渲染视图和同query时间线可连接跨度。
fn joined_span_ms(
    render: &GpuFrameTiming,
    upload: &GpuFrameTiming,
    frame_index: u64,
) -> Option<f64> {
    let work = upload.upload_work.as_ref()?;
    let r = render.timestamp_span?;
    let u = upload.timestamp_span?;
    if render.frame_index != frame_index
        || upload.frame_index != work.upload_index
        || work.render_frame_index != frame_index
        || !work.frame_accepted
        || !work.has_renderable_views
        || r.timeline_domain == 0
        || r.timeline_domain != u.timeline_domain
        || r.timestamp_period_ns.to_bits() != u.timestamp_period_ns.to_bits()
        || !r.timestamp_period_ns.is_finite()
        || r.timestamp_period_ns <= 0.0
        || u.begin_ticks > u.end_ticks
        || u.end_ticks > r.begin_ticks
        || r.begin_ticks > r.end_ticks
    {
        return None;
    }
    let ms = (r.end_ticks - u.begin_ticks) as f64 * f64::from(r.timestamp_period_ns) / 1e6;
    (ms.is_finite() && ms > 0.0).then_some(ms)
}

pub(super) fn validate(frame: &Frame, ready: bool) -> Vec<String> {
    let mut errors = Vec::new();
    if !frame.completed_callback
        || !coverage_ok(frame.coverage)
        || !coverage_ok(frame.upload_coverage)
        || complete_gpu_span_ms(frame).is_none()
    {
        errors.push("真实完成/query覆盖/同时间线完整跨度不成立".into());
    }
    let env = &frame.diagnostics.environment;
    if env.cook_diffuse_lanes_per_output != Some(64)
        || env.cook_algorithm_revision != Some(2)
        || !env.recorded
        || frame.diagnostics.visible_objects != 10000
    {
        errors.push("实际版本/模式/对象/记录合同不符".into());
    }
    if let Some(update) = &env.update {
        if env.evaluation_count > 4_194_304
            || update
                .source_new_bytes
                .checked_add(update.source_replayed_bytes)
                .is_none_or(|b| b > 8_388_608)
        {
            errors.push("真实分帧evaluation/source额度超出".into());
        }
    }
    for sample in &frame.gpu_samples {
        let cook: Vec<_> = sample
            .passes
            .iter()
            .filter(|p| p.pass == ProductionPass::EnvironmentCook)
            .collect();
        if cook.len() != usize::from(env.cook_required)
            || cook
                .iter()
                .any(|p| !p.duration_ms.is_finite() || p.duration_ms <= 0.0)
            || sample
                .passes
                .iter()
                .any(|p| !p.duration_ms.is_finite() || p.duration_ms < 0.0)
            || sample
                .kernels
                .iter()
                .any(|k| !k.duration_ms.is_finite() || k.duration_ms < 0.0)
        {
            errors.push("实际Cook/阶段查询缺失、重复或无效".into());
        }
        if let Some(batch) = sample.environment_batch {
            if batch.recipe_start >= batch.recipe_end
                || !env.cook_required
                || env.recipe_count != batch.recipe_end - batch.recipe_start
            {
                errors.push("查询实际批次绝对recipe范围不符".into());
            }
        }
    }
    if ready
        && (!env.ready
            || env.cook_required
            || env.source_uploaded_bytes != 0
            || env.params_uploaded_bytes != 0
            || env.scalar_updates != 0
            || env.source_updates != 0
            || env.bindings_created != 0
            || env.recipe_count != 0
            || env.evaluation_count != 0
            || env.memory.current_scratch_capacity_bytes != 0)
    {
        errors.push("Ready32仍有ENV更新、Cook、绑定或scratch".into());
    }
    errors
}

#[test]
fn joining_actual_query_spans_rejects_no_render_wrong_frame_or_other_timeline() {
    use crate::production::{GpuTimestampSpan, GpuUploadWork};
    let render = GpuFrameTiming {
        frame_index: 7,
        environment_batch: None,
        upload_work: None,
        timestamp_span: Some(GpuTimestampSpan {
            timeline_domain: 3,
            begin_ticks: 200,
            end_ticks: 500,
            timestamp_period_ns: 2.0,
        }),
        total_ms: 0.0006,
        passes: Vec::new(),
        kernels: Vec::new(),
    };
    let mut upload = GpuFrameTiming {
        frame_index: 11,
        environment_batch: None,
        upload_work: Some(GpuUploadWork {
            upload_index: 11,
            render_frame_index: 7,
            frame_accepted: true,
            has_renderable_views: true,
            ..Default::default()
        }),
        timestamp_span: Some(GpuTimestampSpan {
            timeline_domain: 3,
            begin_ticks: 100,
            end_ticks: 180,
            timestamp_period_ns: 2.0,
        }),
        total_ms: 0.00016,
        passes: Vec::new(),
        kernels: Vec::new(),
    };
    assert_eq!(joined_span_ms(&render, &upload, 7), Some(0.0008));
    upload.upload_work.as_mut().unwrap().has_renderable_views = false;
    assert_eq!(joined_span_ms(&render, &upload, 7), None);
    upload.upload_work.as_mut().unwrap().has_renderable_views = true;
    upload.upload_work.as_mut().unwrap().render_frame_index = 8;
    assert_eq!(joined_span_ms(&render, &upload, 7), None);
    upload.upload_work.as_mut().unwrap().render_frame_index = 7;
    upload.timestamp_span.as_mut().unwrap().timeline_domain = 4;
    assert_eq!(joined_span_ms(&render, &upload, 7), None);
    upload.timestamp_span.as_mut().unwrap().timeline_domain = 3;
    upload.timestamp_span.as_mut().unwrap().end_ticks = 201;
    assert_eq!(joined_span_ms(&render, &upload, 7), None);
}
