//! 先聚合每操作真实提交，再取分位数；同域union保留提交间设备空隙。
use super::model::{GpuTotals, Sample};
use crate::production::{GpuKernelPhase, ProductionPass};

pub(super) fn missing() -> GpuTotals {
    GpuTotals {
        cook_sum_ms: None,
        stage_dfg_sum_ms: None,
        command_sum_ms: None,
        command_union_ms: None,
        gpu_gap_ms: None,
    }
}

pub(super) fn totals(sample: &Sample) -> (GpuTotals, Vec<String>) {
    let mut failures = Vec::new();
    let mut cook = 0.0;
    let mut stage = 0.0;
    let mut command = 0.0;
    let mut spans = Vec::new();
    for submission in &sample.submissions {
        if submission.callback_elapsed_ns.is_none() {
            failures.push(format!(
                "submit{}未观察到真实完成callback",
                submission.ordinal
            ));
        }
        let coverage = submission.coverage;
        if coverage.attempted_frames != 1
            || coverage.scheduled_frames != 1
            || coverage.invalid_results != 0
            || coverage.map_failed_frames != 0
            || coverage.cancelled_frames != 0
            || coverage.slot_exhausted_frames != 0
            || coverage.omitted_kernels != 0
        {
            failures.push(format!(
                "submit{}query coverage异常={coverage:?}",
                submission.ordinal
            ));
        }
        if submission.gpu_samples.len() != 1 {
            failures.push(format!(
                "submit{}实际GPU样本数{}",
                submission.ordinal,
                submission.gpu_samples.len()
            ));
            continue;
        }
        let gpu = &submission.gpu_samples[0];
        if gpu.passes.len() != 1
            || gpu.passes[0].pass != ProductionPass::EnvironmentCook
            || gpu.kernels.len() != usize::from(sample.environment_stage_timing)
            || gpu
                .kernels
                .iter()
                .any(|k| k.phase != GpuKernelPhase::EnvironmentDfg)
        {
            failures.push(format!("submit{}实际父/stage范围错误", submission.ordinal));
            continue;
        }
        let Some(span) = gpu.timestamp_span else {
            failures.push(format!(
                "submit{}没有实际raw timestamp span",
                submission.ordinal
            ));
            continue;
        };
        if span.timeline_domain != sample.timeline_domain
            || !gpu.total_ms.is_finite()
            || !gpu.passes[0].duration_ms.is_finite()
            || gpu.kernels.iter().any(|k| !k.duration_ms.is_finite())
        {
            failures.push(format!("submit{}同域/有限时间合同错误", submission.ordinal));
            continue;
        }
        cook += gpu.passes[0].duration_ms;
        stage += gpu.kernels.iter().map(|k| k.duration_ms).sum::<f64>();
        command += gpu.total_ms;
        spans.push(span);
    }
    if spans.len() != sample.submissions.len() || spans.is_empty() {
        return (missing(), failures);
    }
    let first = spans.first().unwrap();
    let last = spans.last().unwrap();
    let duration = last.end_ticks.checked_sub(first.begin_ticks);
    let gap = if spans.len() == 2 {
        spans[1].begin_ticks.checked_sub(spans[0].end_ticks)
    } else {
        Some(0)
    };
    if duration.is_none()
        || gap.is_none()
        || spans
            .iter()
            .any(|s| s.timestamp_period_ns.to_bits() != first.timestamp_period_ns.to_bits())
    {
        failures.push("不同period或submit间timestamp倒序，拒绝union而非夹成0".into());
    }
    let ms = |ticks: u64| ticks as f64 * f64::from(first.timestamp_period_ns) / 1_000_000.0;
    (
        GpuTotals {
            cook_sum_ms: Some(cook),
            stage_dfg_sum_ms: sample.environment_stage_timing.then_some(stage),
            command_sum_ms: Some(command),
            command_union_ms: duration.map(ms),
            gpu_gap_ms: gap.map(ms),
        },
        failures,
    )
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) * 0.5
    } else {
        values[middle]
    })
}

pub(super) fn group(samples: &[Sample]) -> serde_json::Value {
    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut paired = Vec::new();
    let mut failures = Vec::new();
    for block in 2..10 {
        let rows: Vec<_> = samples
            .iter()
            .filter(|s| s.block == block && s.formal)
            .collect();
        if rows.len() != 4 {
            failures.push(format!("block{block}缺正式预定行"));
            continue;
        }
        for (ai, bi) in [(0, 1), (3, 2)] {
            let (Some(av), Some(bv)) = (
                rows[ai].gpu_totals.cook_sum_ms,
                rows[bi].gpu_totals.cook_sum_ms,
            ) else {
                failures.push(format!("block{block}pair{ai}/{bi}缺Cook"));
                continue;
            };
            a.push(av);
            b.push(bv);
            if av > 0.0 {
                paired.push(bv / av - 1.0);
            } else {
                failures.push(format!("block{block}实际A为0，不能做ratio"));
            }
        }
    }
    let complete = a.len() == 16 && b.len() == 16 && paired.len() == 16 && failures.is_empty();
    let (a50, b50, paired50) = (median(&mut a), median(&mut b), median(&mut paired));
    let p95 = |sorted: &[f64]| {
        sorted
            .get((sorted.len() * 95).div_ceil(100).saturating_sub(1))
            .copied()
    };
    serde_json::json!({
        "formal_samples_expected":32,"formal_pairs_expected":16,"paired_count":paired.len(),
        "a_cook_p50_ms":if complete { a50 } else { None },"b_cook_p50_ms":if complete { b50 } else { None },
        "a_cook_p95_ms":if complete { p95(&a) } else { None },"b_cook_p95_ms":if complete { p95(&b) } else { None },
        "paired_cook_increment_p50":if complete { paired50 } else { None },"paired_sorted":paired,
        "conditional_paired_median_interval":if paired.len()==16 { Some([paired[3],paired[12]]) } else { None },
        "p95_n16_is_sample_max":true,"interval_assumptions_unverified":true,
        "failed_or_missing_rows_not_filtered":true,"failures":failures,
        "FPS":null,"original_cost_gate_replaced":false,
    })
}
