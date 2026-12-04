//! 帧身份/真实执行/完整查询是报告前提；GPU时钟缺失不制造成本值。
use super::*;
use crate::production::GpuKernelPhase;

fn coverage(c: GpuTimingCoverage) -> bool {
    c.slot_exhausted_frames == 0
        && c.map_failed_frames == 0
        && c.invalid_results == 0
        && c.cancelled_frames == 0
        && c.omitted_kernels == 0
}

pub(super) fn check(
    frame: &model::Frame,
    lod: bool,
    timestamps: bool,
    sources: u32,
    stable: bool,
) -> Vec<String> {
    let mut failures = Vec::new();
    let d = &frame.diagnostics;
    if !frame.completed_callback {
        failures.push("实际提交完成回调缺失".into());
    }
    if d.visible_objects != sources || !d.preparation.recorded || !d.capabilities.gpu_visibility {
        failures.push("来源对象/CPU记录/生产可见性能力不符".into());
    }
    if frame.lod_active_views[0] != lod
        || frame.lod_active_views[1..].iter().any(|v| *v)
        || (lod && !d.capabilities.gpu_mesh_lod)
        || d.work.indirect_indexed_draw_calls == 0
    {
        failures.push("实际LOD consumer/view/indirect状态不符".into());
    }
    if stable
        && (d.uploaded_vertex_bytes != 0
            || d.uploaded_index_bytes != 0
            || d.uploaded_instance_bytes != 0
            || d.replayed_upload_bytes != 0)
    {
        failures.push("稳定帧仍有几何/实例上传或历史重放".into());
    }
    if !timestamps {
        if !frame.gpu_samples.is_empty() || !frame.upload_gpu_samples.is_empty() {
            failures.push("显式CPU-only却出现GPU计时样本".into());
        }
        return failures;
    }
    if !coverage(frame.coverage)
        || !coverage(frame.upload_coverage)
        || frame.coverage.scheduled_frames == 0
        || frame.upload_coverage.scheduled_frames == 0
    {
        failures.push("查询失败/超额/取消/遗漏或从未实际scheduled".into());
    }
    if frame.gpu_samples.len() != 1 || frame.upload_gpu_samples.len() != 1 {
        failures.push("本帧render/upload查询缺失或重复".into());
    }
    for sample in &frame.gpu_samples {
        if sample.frame_index != d.frame_index
            || !sample.total_ms.is_finite()
            || sample.total_ms <= 0.0
            || sample
                .passes
                .iter()
                .any(|p| !p.duration_ms.is_finite() || p.duration_ms < 0.0)
            || sample
                .kernels
                .iter()
                .any(|k| !k.duration_ms.is_finite() || k.duration_ms < 0.0)
        {
            failures.push("render查询错帧/非有限/负数".into());
        }
        if sample
            .passes
            .iter()
            .filter(|p| p.pass == ProductionPass::HdrForward)
            .count()
            != 1
            || sample
                .passes
                .iter()
                .filter(|p| p.pass == ProductionPass::GpuMeshLod)
                .count()
                != usize::from(lod)
        {
            failures.push("主光栅或LOD父query集合不符".into());
        }
        if lod {
            for phase in [
                GpuKernelPhase::MeshLodSelect,
                GpuKernelPhase::MeshLodCountScan,
                GpuKernelPhase::MeshLodScatterVisible,
                GpuKernelPhase::MeshLodWriteArguments,
            ] {
                if sample
                    .kernels
                    .iter()
                    .filter(|k| k.phase == phase && k.view_index == 0)
                    .count()
                    != 1
                {
                    failures.push(format!("实际LOD细阶段{phase:?}缺失/重复"));
                }
            }
            let dispatches: u32 = d
                .cpu_pass_timings
                .iter()
                .filter(|p| p.pass == ProductionPass::GpuMeshLod)
                .map(|p| p.work.compute_dispatches)
                .sum();
            let kernels = sample
                .kernels
                .iter()
                .filter(|k| {
                    matches!(
                        k.phase,
                        GpuKernelPhase::MeshLodSelect
                            | GpuKernelPhase::MeshLodCountScan
                            | GpuKernelPhase::MeshLodScanLevels
                            | GpuKernelPhase::MeshLodScatterVisible
                            | GpuKernelPhase::MeshLodWriteArguments
                    )
                })
                .count();
            if dispatches == 0 || kernels != dispatches as usize {
                failures.push("实际LOD compute dispatch没有逐项query覆盖".into());
            }
        }
    }
    if let (Some(render), Some(upload)) =
        (frame.gpu_samples.first(), frame.upload_gpu_samples.first())
    {
        let matched = upload.upload_work.as_ref().is_some_and(|work| {
            work.render_frame_index == d.frame_index
                && work.upload_index == upload.frame_index
                && work.frame_accepted
                && work.has_renderable_views
        });
        if !matched || !upload.total_ms.is_finite() || upload.total_ms < 0.0 {
            failures.push("上传query身份/接受/视图/非负域不符".into());
        }
        match (&upload.timestamp_span, &render.timestamp_span) {
            (Some(u), Some(r))
                if u.timeline_domain != 0
                    && u.timeline_domain == r.timeline_domain
                    && u.timestamp_period_ns.to_bits() == r.timestamp_period_ns.to_bits()
                    && r.timestamp_period_ns.is_finite()
                    && r.timestamp_period_ns > 0.0
                    && u.begin_ticks <= u.end_ticks
                    && u.end_ticks <= r.begin_ticks
                    && r.begin_ticks < r.end_ticks => {}
            _ => failures.push("真实upload/render tick域、次序或周期不符".into()),
        }
    }
    failures
}

pub(super) fn pass(frame: &model::Frame, pass: ProductionPass) -> Option<f64> {
    if frame.gpu_samples.len() != 1 {
        return None;
    }
    let sample = &frame.gpu_samples[0];
    if sample.frame_index != frame.diagnostics.frame_index {
        return None;
    }
    let values: Vec<_> = sample.passes.iter().filter(|p| p.pass == pass).collect();
    (values.len() == 1)
        .then(|| values[0].duration_ms)
        .filter(|v| v.is_finite() && *v >= 0.0)
}

pub(super) fn whole(frame: &model::Frame) -> Option<f64> {
    let sample = frame.gpu_samples.first()?;
    (frame.gpu_samples.len() == 1
        && sample.frame_index == frame.diagnostics.frame_index
        && sample.total_ms.is_finite()
        && sample.total_ms > 0.0)
        .then_some(sample.total_ms)
}

pub(super) fn joined(frame: &model::Frame) -> Option<f64> {
    let u = frame.upload_gpu_samples.first()?.timestamp_span.as_ref()?;
    let r = frame.gpu_samples.first()?.timestamp_span.as_ref()?;
    if u.timeline_domain == 0
        || u.timeline_domain != r.timeline_domain
        || u.timestamp_period_ns.to_bits() != r.timestamp_period_ns.to_bits()
    {
        return None;
    }
    Some(r.end_ticks.checked_sub(u.begin_ticks)? as f64 * f64::from(r.timestamp_period_ns) / 1e6)
}
