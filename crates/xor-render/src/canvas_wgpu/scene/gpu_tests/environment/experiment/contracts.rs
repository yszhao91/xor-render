//! 同一编码帧的真实六/五/零阶段与Ready32合同；缺失失败不能用邻帧样本替代。
use super::sampling::Frame;
use crate::production::{GpuKernelPhase, ProductionPass};

const PHASES: [GpuKernelPhase; 6] = [
    GpuKernelPhase::EnvironmentConvert,
    GpuKernelPhase::EnvironmentMips,
    GpuKernelPhase::EnvironmentProjection,
    GpuKernelPhase::EnvironmentDiffuse,
    GpuKernelPhase::EnvironmentPrefilter,
    GpuKernelPhase::EnvironmentDfg,
];

pub(super) fn frame(frame: &Frame, lanes: u32, cook: bool, dfg: bool, stages: bool) -> Vec<String> {
    let mut failures = Vec::new();
    let diag = &frame.diagnostics;
    let env = &diag.environment;
    if !frame.completed_callback {
        failures.push("未完成实际submitted-work-done回调".into());
    }
    if env.cook_diffuse_lanes_per_output != Some(lanes) || env.cook_algorithm_revision != Some(2) {
        failures.push("实际HDR版本mode/算法身份不符".into());
    }
    if env.cook_required != cook || env.dfg_cook_required != dfg || !env.recorded {
        failures.push("Cook/DFG/recorded实际事件不符".into());
    }
    if diag.visible_objects != 10000 {
        failures.push(format!("实际可见对象数={}", diag.visible_objects));
    }
    if cook {
        if env.source_uploaded_bytes == 0
            || env.params_uploaded_bytes != 64
            || env.evaluation_count == 0
        {
            failures.push("Cook没有真实源/64B参数Copy或评估工作".into());
        }
    } else if !env.ready
        || env.source_uploaded_bytes != 0
        || env.params_uploaded_bytes != 0
        || env.scalar_updates != 0
        || env.source_updates != 0
        || env.bindings_created != 0
        || env.recipe_count != 0
        || env.evaluation_count != 0
        || env.memory.current_scratch_capacity_bytes != 0
    {
        failures.push("Ready32仍有ENV源/参数/BG/生成/scratch事件".into());
    }
    if frame.gpu_samples.len() != 1 {
        failures.push(format!("真实查询样本数={}", frame.gpu_samples.len()));
    }
    for sample in &frame.gpu_samples {
        if sample.frame_index != diag.frame_index
            || !sample.total_ms.is_finite()
            || sample.total_ms < 0.0
        {
            failures.push("实际查询错帧/wholeframe非有限".into());
        }
        let parents: Vec<_> = sample
            .passes
            .iter()
            .filter(|p| p.pass == ProductionPass::EnvironmentCook)
            .collect();
        if parents.len() != usize::from(cook) {
            failures.push("EnvironmentCook父查询缺失或重复".into());
        }
        let actual: Vec<_> = sample
            .kernels
            .iter()
            .filter(|k| PHASES.contains(&k.phase))
            .collect();
        let expected = if cook && stages {
            if dfg {
                6
            } else {
                5
            }
        } else {
            0
        };
        if actual.len() != expected {
            failures.push(format!("ENV细阶段数={} expected={expected}", actual.len()));
        }
        for (index, kernel) in actual.iter().enumerate() {
            if PHASES.get(index) != Some(&kernel.phase)
                || kernel.view_index != 0
                || kernel.scan_level != 0
            {
                failures.push("ENV细阶段顺序/视图/层级不符".into());
            }
        }
        if sample
            .passes
            .iter()
            .any(|p| !p.duration_ms.is_finite() || p.duration_ms < 0.0)
            || sample
                .kernels
                .iter()
                .any(|k| !k.duration_ms.is_finite() || k.duration_ms < 0.0)
        {
            failures.push("GPU阶段非有限/负时间".into());
        }
    }
    let coverage = frame.coverage;
    if coverage.map_failed_frames
        + coverage.invalid_results
        + coverage.slot_exhausted_frames
        + coverage.cancelled_frames
        + coverage.omitted_kernels
        > 0
    {
        failures.push("查询coverage存在失败/取消/超额".into());
    }
    failures
}

pub(super) fn parent_ms(frame: &Frame) -> Option<f64> {
    let gpu = frame.gpu_samples.first()?;
    let mut parents = gpu
        .passes
        .iter()
        .filter(|p| p.pass == ProductionPass::EnvironmentCook);
    let duration = parents.next()?.duration_ms;
    (parents.next().is_none() && duration.is_finite() && duration > 0.0).then_some(duration)
}

pub(super) fn whole_ms(frame: &Frame) -> Option<f64> {
    let time = frame.gpu_samples.first()?.total_ms;
    (frame.gpu_samples.len() == 1 && time.is_finite() && time > 0.0).then_some(time)
}

/// 两模式只改变Diffuse分工；实际ABI/recipe/工作量/资源与上传必须相同。
pub(super) fn same_work(a: &Frame, b: &Frame) -> bool {
    let work = |frame: &Frame| {
        let d = &frame.diagnostics;
        let e = &d.environment;
        [
            u64::from(e.recipe_count),
            e.evaluation_count,
            e.source_uploaded_bytes,
            e.params_uploaded_bytes,
            e.memory.current_capacity_bytes,
            e.memory.current_scratch_capacity_bytes,
            d.frame_upload_bytes,
            u64::from(d.frame_upload_copy_commands),
            d.frame_staging_capacity_bytes,
            u64::from(d.visible_objects),
            u64::from(d.draw_calls),
            u64::from(d.work.compute_dispatches),
        ]
    };
    work(a) == work(b)
}
