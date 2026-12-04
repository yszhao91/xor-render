//! 固定On/Off ABBA控制仅改变阶段仪表；不拿Off替代原On成本门槛。
use super::*;
use crate::production::ProductionPass;

#[test]
#[ignore = "真实GPU release：固定同exe阶段查询On/Off各16对ABBA，原工作/父查询/32Ready保持"]
fn hdr_stage_query_on_off_abba_keeps_complete_work_and_parent_timing() {
    let (device, queue) = device(true);
    let fixture1 = fixture::Fixture::new(1024);
    let fixture4 = fixture::Fixture::new(4096);
    let mut failures = Vec::new();
    let mut groups = Vec::new();
    for fixture in [&fixture1, &fixture4] {
        for reuse in [false, true] {
            for policy in [
                EnvironmentUpdatePolicy::Immediate,
                EnvironmentUpdatePolicy::Bounded,
            ] {
                let group = format!("e39-query-w{}-reuse{reuse}-{policy:?}", fixture.width);
                let mut labels = Vec::new();
                for block in 0..10 {
                    for (slot, stage_on) in [true, false, false, true].into_iter().enumerate() {
                        let label = format!("{group}-block{block}-slot{slot}-on{stage_on}");
                        let mut sample = sample::record_with_stage_timing(
                            fixture, &device, &queue, policy, reuse, stage_on, &label,
                        );
                        for (index, frame) in sample
                            .warmup_update
                            .iter()
                            .chain(&sample.update)
                            .enumerate()
                        {
                            let kernels = frame
                                .gpu_samples
                                .iter()
                                .flat_map(|sample| &sample.kernels)
                                .filter(|kernel| {
                                    kernel.phase.parent_pass() == ProductionPass::EnvironmentCook
                                })
                                .count();
                            let expected = frame.diagnostics.environment.cook_required && stage_on;
                            if (kernels != 0) != expected {
                                sample.failures.push(format!(
                                    "frame{index}实际阶段query数={kernels}，预选On={stage_on}"
                                ));
                            }
                        }
                        failures.extend(sample.failures.iter().map(|s| format!("{label} {s}")));
                        // 所有失败update、Ready、实际query与refund先保存，再汇总断言。
                        save(&label, &serde_json::to_value(&sample).unwrap());
                        labels.push(label);
                    }
                }
                let report = serde_json::json!({
                    "schema":"E39_STAGE_QUERY_ABBA_R1", "label":group,
                    "source_width":fixture.width, "reuse_ready_dfg":reuse,
                    "policy":policy, "labels_in_actual_order":labels,
                    "warmup_blocks":2, "formal_blocks":8, "formal_samples":32,
                    "adjacent_pairs":16, "ready_frames_per_sample":32,
                    "actual_device_mode":"automatic", "parent_queries_unchanged":true,
                    "shader_samples_and_quotas_unchanged":true,
                    "original_cost_gate_not_replaced":true,
                });
                save(&format!("{group}-group"), &report);
                groups.push(report);
            }
        }
    }
    save(
        "e39-stage-query-abba-summary",
        &serde_json::json!({
            "schema":"E39_STAGE_QUERY_ABBA_R1", "groups":groups,
            "actual_limits":format!("{:?}", device.limits()),
            "formal_samples":256, "warmup_samples":64, "formal_pairs":128,
            "failures":failures, "no_failed_sample_filtering":true,
            "product_default":"Immediate", "source_preparation_excluded":true,
            "clock_locked":false, "driver_cache_cleared":false,
            "original_instrumented_cost_failure_preserved":true, "FPS":null,
        }),
    );
    assert!(
        failures.is_empty(),
        "阶段query控制实验合同失败={failures:?}"
    );
}
