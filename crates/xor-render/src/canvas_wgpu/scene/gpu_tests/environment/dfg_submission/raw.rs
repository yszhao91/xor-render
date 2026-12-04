//! 从实际u64le query字节独立复算，不调用生产timestamp decoder或expected标签。
use super::model::Sample;
use crate::production::ProductionPass;

pub(super) fn validate(sample: &Sample) -> Vec<String> {
    let mut failures = Vec::new();
    for submission in &sample.submissions {
        if submission.raw_queries.len() != 1 || submission.gpu_samples.len() != 1 {
            failures.push(format!(
                "submit{}actual raw/decoded样本不完整",
                submission.ordinal
            ));
            continue;
        }
        let raw = &submission.raw_queries[0];
        let gpu = &submission.gpu_samples[0];
        if raw.query_bytes.len() != raw.query_count * 8
            || raw.map_state != 1
            || raw.frame_index != gpu.frame_index
            || raw.timeline_domain != sample.timeline_domain
            || !raw.timestamp_period_ns.is_finite()
            || raw.timestamp_period_ns <= 0.0
        {
            failures.push(format!(
                "submit{}原map/slot/domain/bytes合同错误",
                submission.ordinal
            ));
            continue;
        }
        let ticks: Vec<_> = raw
            .query_bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|bytes| u64::from_le_bytes(*bytes))
            .collect();
        let range = |indices: [usize; 2]| {
            let start = *ticks.get(indices[0])?;
            let end = *ticks.get(indices[1])?;
            end.checked_sub(start).map(|delta| (start, end, delta))
        };
        let ms = |delta: u64| delta as f64 * f64::from(raw.timestamp_period_ns) / 1_000_000.0;
        let Some((frame_begin, frame_end, frame_delta)) = range(raw.frame_query_indices) else {
            failures.push("实际frame raw query缺失/倒序".into());
            continue;
        };
        if gpu.total_ms.to_bits() != ms(frame_delta).to_bits()
            || gpu.timestamp_span.is_none_or(|span| {
                span.begin_ticks != frame_begin
                    || span.end_ticks != frame_end
                    || span.timeline_domain != raw.timeline_domain
                    || span.timestamp_period_ns.to_bits() != raw.timestamp_period_ns.to_bits()
            })
        {
            failures.push("原full command raw ticks与公开样本不同".into());
        }
        let mut previous_end = frame_begin;
        for (index, pass) in raw.pass_ranges.iter().enumerate() {
            let Some((begin, end, delta)) = range(pass.query_indices) else {
                failures.push("实际parent raw query缺失/倒序".into());
                continue;
            };
            if begin < previous_end
                || end > frame_end
                || gpu.passes.get(index).is_none_or(|reported| {
                    reported.pass != pass.pass
                        || reported.duration_ms.to_bits() != ms(delta).to_bits()
                })
            {
                failures.push("实际parent raw越frame/顺序错误/公开毫秒不符".into());
            }
            previous_end = end;
        }
        let mut previous_kernel_end = None;
        for (index, kernel) in raw.kernel_ranges.iter().enumerate() {
            let Some((begin, end, delta)) = range(kernel.query_indices) else {
                failures.push("实际kernel raw query缺失/倒序".into());
                continue;
            };
            let parent = raw
                .pass_ranges
                .iter()
                .find(|p| p.pass == kernel.phase.parent_pass())
                .and_then(|p| range(p.query_indices));
            if parent.is_none_or(|(pbegin, pend, _)| begin < pbegin || end > pend)
                || previous_kernel_end.is_some_and(|previous| begin < previous)
                || gpu.kernels.get(index).is_none_or(|reported| {
                    reported.phase != kernel.phase
                        || reported.view_index != kernel.view_index
                        || reported.scan_level != kernel.scan_level
                        || reported.duration_ms.to_bits() != ms(delta).to_bits()
                })
            {
                failures.push("实际kernel raw越parent/顺序错误/公开毫秒不符".into());
            }
            previous_kernel_end = Some(end);
        }
        if raw.pass_ranges.len() != 1
            || raw.pass_ranges[0].pass != ProductionPass::EnvironmentCook
            || raw.kernel_ranges.len() != usize::from(sample.environment_stage_timing)
            || raw.query_count != 2 + 2 * (raw.pass_ranges.len() + raw.kernel_ranges.len())
        {
            failures.push("实际写入query mapping与DFG操作范围不符".into());
        }
    }
    failures
}
