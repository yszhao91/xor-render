//! 原同步与真实Service输出在同一Device/API/策略上逐位比较，不引入新数值容差。
use super::super::support::Harness;
use super::*;

#[test]
#[ignore = "真实GPU/线程：冻结1024HDR Service→Canvas与原Importer完整派生/最终像素逐位一致"]
fn threaded_hdr_matches_synchronous_complete_gpu_cook_in_both_update_policies() {
    let (device, queue) = support::device();
    let input = source::request(40);
    let expected = source::synchronous(&input);
    let mut harness = Harness::new(1024 * 1024 * 1024);
    harness.service.request(input).unwrap();
    let prepared = harness.result();
    source::compare(&prepared.asset, &expected);
    assert_ne!(
        prepared.timings.worker_thread_id,
        format!("{:?}", std::thread::current().id())
    );
    assert_eq!(prepared.timings.attempt, 1);
    support::report(
        "e40-gpu-worker-source",
        serde_json::json!({
            "source_sha256":source::SOURCE_SHA,"source_size":[1024,512],
            "content_id":prepared.asset.content_id(),"quantization":format!("{:?}",prepared.asset.quantization()),
            "timings":format!("{:?}",prepared.timings),"cpu_asset_bitwise_equal":true,
            "same_payload_revision_has_no_claimed_pixel_change":true,
        }),
    );
    for policy in [
        EnvironmentUpdatePolicy::Immediate,
        EnvironmentUpdatePolicy::Bounded,
    ] {
        let label = format!("e40-gpu-equivalent-{policy:?}");
        let mut actual = support::renderer(&device, policy);
        let mut reference = support::renderer(&device, policy);
        let latest_scalar = support::input(&prepared.asset);
        assert!(actual
            .install_prepared_environment(&prepared.asset, &latest_scalar)
            .unwrap());
        assert!(reference
            .install_prepared_environment(&expected, &latest_scalar)
            .unwrap());
        // CPU准备/原子目录安装都不能凭空产生GPU版本；NoRender也不Cook。
        let no_render = frame::draw(&mut actual, &device, &queue, false);
        support::save(&format!("{label}-no-render"), "rgba", &no_render);
        let cold = &actual.diagnostics().environment;
        assert!(!cold.recorded && !cold.cook_required);
        assert_eq!(cold.source_uploaded_bytes, 0);
        assert_eq!(cold.memory.live_capacity_bytes, 0);
        assert!(actual.test_prepared_environment_outputs().is_none());
        if let Some(update) = &cold.update {
            assert!(update.active.is_none() && update.candidate.is_none());
        }
        support::report(
            &format!("{label}-cpu-is-not-hdr-ready"),
            serde_json::json!({
                "actual_current_ready_fact":cold.ready,"requested_hdr_outputs_present":false,
                "recorded":cold.recorded,"cook":cold.cook_required,"environment_memory":cold.memory,
            }),
        );
        let actual_pixels = frame::ready(
            &mut actual,
            &device,
            &queue,
            &prepared.asset,
            &format!("{label}-worker"),
        );
        let expected_pixels = frame::ready(
            &mut reference,
            &device,
            &queue,
            &expected,
            &format!("{label}-sync"),
        );
        assert_eq!(
            actual_pixels, expected_pixels,
            "{label}最终生产附件不得偏离同步参考"
        );
        let actual_outputs = actual.test_prepared_environment_outputs().unwrap();
        let expected_outputs = reference.test_prepared_environment_outputs().unwrap();
        readback::compare(&actual_outputs, &expected_outputs, &device, &queue, &label);
        assert_eq!(
            actual
                .diagnostics()
                .environment
                .memory
                .current_capacity_bytes,
            reference
                .diagnostics()
                .environment
                .memory
                .current_capacity_bytes
        );
        // paired observer退出后再验证稳定帧，无Source/Params Copy、Cook或新BG。
        drop(actual_outputs);
        drop(expected_outputs);
        for index in 0..2 {
            let stable = frame::draw(&mut actual, &device, &queue, true);
            support::save(&format!("{label}-stable{index}"), "rgba", &stable);
            assert_eq!(stable, actual_pixels);
            let stable_stats = &actual.diagnostics().environment;
            assert!(stable_stats.ready && !stable_stats.cook_required);
            assert_eq!(
                (
                    stable_stats.source_uploaded_bytes,
                    stable_stats.params_uploaded_bytes,
                    stable_stats.bindings_created
                ),
                (0, 0, 0)
            );
            assert_eq!(stable_stats.memory.current_scratch_capacity_bytes, 0);
            assert_eq!(stable_stats.memory.retained_capacity_bytes, 0);
            assert!(stable_stats.memory.live_capacity_bytes <= stable_stats.memory.budget_bytes);
        }
        drop(actual);
        drop(reference);
    }
    drop(prepared);
    harness.drain();
    assert_eq!(harness.service.diagnostics().tracked_source_count, 0);
    assert_eq!(
        harness.service.diagnostics().tracked_live_bytes,
        ENVIRONMENT_PREPARATION_CONTROL_BYTES
    );
}
