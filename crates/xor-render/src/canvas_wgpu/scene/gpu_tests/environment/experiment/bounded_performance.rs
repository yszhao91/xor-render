//! E39固定协议记录：峰值分摊、完整工作、总成本与发布延迟分别报告。
use super::*;
use crate::production::EnvironmentUpdatePolicy;

mod observation;
mod sample;
mod stage_ablation;

fn save(label: &str, value: &serde_json::Value) {
    super::super::super::image::save(label, "json", &serde_json::to_vec_pretty(value).unwrap());
    eprintln!("E39 saved {label}");
}

#[test]
#[ignore = "真实GPU release：固定Immediate/Bounded双源cold/reuse各16对ABBA，每更新32Ready"]
fn bounded_hdr_abba_records_full_update_peak_total_cost_and_publication_latency() {
    let (device, queue) = device(true);
    let fixture1 = fixture::Fixture::new(1024);
    let fixture4 = fixture::Fixture::new(4096);
    let mut failures = Vec::new();
    let mut seeds = Vec::new();
    for policy in [
        EnvironmentUpdatePolicy::Immediate,
        EnvironmentUpdatePolicy::Bounded,
    ] {
        let label = format!("e39-first-process-AB-{policy:?}");
        let sample = sample::record(&fixture1, &device, &queue, policy, false, &label);
        failures.extend(sample.failures.iter().map(|s| format!("{label} {s}")));
        save(&label, &serde_json::to_value(&sample).unwrap());
        seeds.push(label);
    }
    let mut groups = Vec::new();
    for fixture in [&fixture1, &fixture4] {
        for reuse in [false, true] {
            let group = format!("e39-w{}-reuse{reuse}", fixture.width);
            let mut labels = Vec::new();
            for block in 0..8 {
                for (slot, policy) in [
                    EnvironmentUpdatePolicy::Immediate,
                    EnvironmentUpdatePolicy::Bounded,
                    EnvironmentUpdatePolicy::Bounded,
                    EnvironmentUpdatePolicy::Immediate,
                ]
                .into_iter()
                .enumerate()
                {
                    let label = format!("{group}-block{block}-slot{slot}-{policy:?}");
                    let sample = sample::record(fixture, &device, &queue, policy, reuse, &label);
                    failures.extend(sample.failures.iter().map(|s| format!("{label} {s}")));
                    save(&label, &serde_json::to_value(&sample).unwrap());
                    labels.push(label);
                }
            }
            let report = serde_json::json!({
                "label":group,"source_width":fixture.width,"reuse_ready_dfg":reuse,
                "labels_in_actual_order":labels,"formal_samples":32,"adjacent_pairs":16,
                "source1_revision":fixture.first.environments[0].revision(),
                "source2_revision":fixture.updated.environments[0].revision(),
                "content_id":fixture.first.environments[0].content_id(),
                "source_changed_pixels":false,"prepared_fixture_cpu_ns":fixture.preparation_ns,
                "objects":fixture.scene.objects.len(),"view_extent":[256,256],
                "fixture":"same prepared Gaussian sigma=.06, 10000 visible plane instances",
                "policy_changes_only_update_schedule":true,"actual_device_mode":"automatic",
                "env_stage_instrumentation":true,"shadow":"Disabled","bloom":false,
                "gpu_visibility":false,"FPS":null,
            });
            save(&format!("{group}-group"), &report);
            groups.push(report);
        }
    }
    save(
        "e39-bounded-abba-summary",
        &serde_json::json!({
            "experiment":"E39_SAME_EXE_SAME_CAPS_IMMEDIATE_BOUNDED_ABBA_R1",
            "actual_limits":format!("{:?}",device.limits()),"seeds":seeds,"groups":groups,
            "formal_samples":128,"formal_pairs":64,"ready_frames_per_sample":32,
            "failures":failures,"no_failed_sample_filtering":true,
            "clock_locked":false,"other_load_controlled":false,
            "driver_cache_history":"initial AB then fixed same-process fresh renderer objects",
            "source_preparation_excluded":true,"product_default":"Immediate",
            "automatic_deployment":false,"conditional_interval_only":true,
            "assumptions_not_verified":true,"FPS":null,
        }),
    );
    assert!(
        failures.is_empty(),
        "E39实际查询/完整工作/Ready/退款合同失败={failures:?}"
    );
}
