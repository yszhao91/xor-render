//! ABBA 配对、自适应迭代与 create-once 附件；失败附件不能覆盖重写。

use super::super::workloads::Workload;
use super::{
    config::Config,
    measure::{self, Arm},
    report,
};
use serde_json::json;
use std::{fs::OpenOptions, io::Write};
use web_time::Instant;

pub(super) fn run() {
    let config = Config::read();
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&config.output)
        .expect("证据路径必须不存在，不能覆盖失败或已冻结附件");
    let metadata = report::metadata();
    let mut rows = Vec::new();
    for &size in &config.sizes {
        for &kind in &config.kinds {
            if !config
                .thresholds
                .iter()
                .any(|&t| config.selected(size, kind, t))
            {
                continue;
            }
            let fixture_start = Instant::now();
            let workload = Workload::new(kind, size);
            let fixture_ns = fixture_start.elapsed().as_nanos();
            let charged = workload.fixture.used_bytes();
            for &threshold in &config.thresholds {
                if !config.selected(size, kind, threshold) {
                    continue;
                }
                // 完整身份和顺序 oracle 在计时外执行，不能加入主消融耗时。
                measure::verify(&workload, threshold);
                for warm in [false, true] {
                    let arm = Arm::Indexed { threshold, warm };
                    let mut cache = None;
                    let mut linear_cache = None;
                    let base_pilot = measure::run(Arm::Linear, &workload, 1, &mut linear_cache);
                    let candidate_pilot = measure::run(arm, &workload, 1, &mut cache);
                    let slow_ns = base_pilot.total_ns.max(candidate_pilot.total_ns).max(1);
                    let iterations = (config.target_ns / slow_ns).clamp(1, 2048) as usize;
                    // pilot 建立热容量，再加独立预热；冷分支始终不复用容量。
                    measure::run(Arm::Linear, &workload, iterations, &mut linear_cache);
                    measure::run(arm, &workload, iterations, &mut cache);
                    let mut linear = Vec::new();
                    let mut indexed = Vec::new();
                    for round in 0..config.samples {
                        // 连续两个配对轮是 A B B A；各分支得到至少30个批次。
                        if round.is_multiple_of(2) {
                            linear.push(measure::run(
                                Arm::Linear,
                                &workload,
                                iterations,
                                &mut linear_cache,
                            ));
                            indexed.push(measure::run(arm, &workload, iterations, &mut cache));
                        } else {
                            indexed.push(measure::run(arm, &workload, iterations, &mut cache));
                            linear.push(measure::run(
                                Arm::Linear,
                                &workload,
                                iterations,
                                &mut linear_cache,
                            ));
                        }
                    }
                    assert_eq!(workload.fixture.used_bytes(), charged);
                    assert!(cache.as_ref().is_none_or(|v| v.map.is_empty()));
                    for lease in &workload.fixture.leases {
                        assert_eq!(lease.reference_count(), 1);
                    }
                    let baseline = report::samples(&linear, workload.events.len());
                    let candidate = report::samples(&indexed, workload.events.len());
                    let baseline_ns = baseline["ns_per_frame_total"]["median"].as_f64().unwrap();
                    let candidate_ns = candidate["ns_per_frame_total"]["median"].as_f64().unwrap();
                    rows.push(json!({
                        "workload": workload.kind.name(), "unique_allocations": size,
                        "events": workload.events.len(), "domains": workload.fixture.budgets.len(),
                        "threshold": threshold, "cache_mode": if warm { "warm" } else { "cold" },
                        "iterations_per_batch": iterations, "fixture_ns_outside_measurement": fixture_ns,
                        "copy_count": workload.expected_copies.len(), "read_count": workload.expected_reads.len(),
                        "baseline": baseline, "candidate": candidate,
                        "median_total_reduction_percent": (1.0 - candidate_ns / baseline_ns) * 100.0,
                        "identity_order_and_account_oracle": "passed",
                    }));
                    println!(
                        "lease CPU {:?} N={size} threshold={threshold} warm={warm} batches={} iterations={iterations} baseline={baseline_ns:.0}ns candidate={candidate_ns:.0}ns",
                        kind, config.samples
                    );
                }
            }
            let budgets = workload.fixture.budgets.clone();
            drop(workload);
            assert!(budgets.iter().all(|budget| budget.used_bytes() == 0));
        }
    }
    assert!(!rows.is_empty(), "过滤条件未选择任何可测用例，请检查参数");
    let result = json!({
        "schema": "xor.frame-lease-cpu-ablation.v1", "metadata": metadata,
        "production_threshold": super::super::state::SMALL_LEASE_LIMIT,
        "max_cached_index_capacity": super::super::state::MAX_CACHED_INDEX_CAPACITY,
        "samples_per_arm": config.samples, "target_batch_ns": config.target_ns,
        "full_matrix": config.full_matrix, "rows": rows,
        "semantics": "相同事件、owned API、真实 Arc clone/drop；ABBA 配对；lookup/finish/drop全计",
        "limits": "未测物理分配量、GPU/整帧渲染耗时；完成/取消真实GPU合同需单独回归",
    });
    serde_json::to_writer_pretty(&mut output, &result).unwrap();
    output.write_all(b"\n").unwrap();
    output.sync_all().unwrap();
    println!(
        "lease CPU create-once evidence: {}",
        config.output.display()
    );
}
