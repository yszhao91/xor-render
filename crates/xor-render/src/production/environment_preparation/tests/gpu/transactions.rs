//! A保持可见；最新标量来自安装时，服务latest权限在真实Canvas提交前检查。
use super::super::support::{attach, Gate, Harness, ReleaseGate};
use super::*;

fn install_latest(
    service: &EnvironmentPreparationService,
    renderer: &mut WgpuCanvasRenderer,
    result: &EnvironmentPreparedResult,
    scalar: &CanvasSceneEnvironment,
) -> bool {
    // 与原生宿主相同公开合同；facade不能自行猜测另一服务scope/请求generation。
    if !service.is_latest(&result.handle) {
        return false;
    }
    renderer
        .install_prepared_environment(&result.asset, scalar)
        .unwrap()
}

#[test]
#[ignore = "真实GPU/线程：AReady保持/正在准备B取消/latest scalar原子安装C/旧结果不得覆盖"]
fn preparing_and_obsolete_cpu_results_cannot_replace_active_gpu_or_latest_scalars() {
    let (device, queue) = support::device();
    for policy in [
        EnvironmentUpdatePolicy::Immediate,
        EnvironmentUpdatePolicy::Bounded,
    ] {
        let label = format!("e40-gpu-transaction-{policy:?}");
        let mut harness = Harness::new(1024 * 1024 * 1024);
        harness.service.request(source::request(1)).unwrap();
        let a = harness.result();
        let mut actual = support::renderer(&device, policy);
        let mut scalar = support::input(&a.asset);
        assert!(install_latest(&harness.service, &mut actual, &a, &scalar));
        let a_pixels = frame::ready(
            &mut actual,
            &device,
            &queue,
            &a.asset,
            &format!("{label}-a-ready"),
        );
        collision::reject_hidden_active_identity(&mut actual, &a.asset, &scalar, &label);
        let gate = Gate::new(EnvironmentPreparationStage::Probe, false);
        let _release = ReleaseGate(gate.clone());
        let b = harness.service.request(source::request(2)).unwrap();
        attach(&b, &gate);
        drop(harness.service.pump());
        gate.wait_hit();
        let while_preparing = frame::draw(&mut actual, &device, &queue, true);
        support::save(
            &format!("{label}-a-while-b-worker"),
            "rgba",
            &while_preparing,
        );
        assert_eq!(while_preparing, a_pixels);
        assert!(harness.service.diagnostics().heavy_pending);
        assert_eq!(actual.diagnostics().environment.source_uploaded_bytes, 0);
        assert!(!actual.diagnostics().environment.cook_required);
        // 此刻只变实际A的权威标量；旧准备描述符没有携带scalar快照。
        scalar.intensity = 1.5;
        scalar.rotation_xyzw = [
            0.0,
            0.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ];
        scalar = scalar.validate().unwrap();
        actual.set_environment(&scalar).unwrap();
        let scalar_a = frame::draw(&mut actual, &device, &queue, true);
        support::save(&format!("{label}-a-latest-scalar"), "rgba", &scalar_a);
        let expected_a = source::synchronous(&source::request(1));
        let mut fresh_a = support::renderer(&device, policy);
        fresh_a
            .install_prepared_environment(&expected_a, &scalar)
            .unwrap();
        let fresh_scalar_a = frame::ready(
            &mut fresh_a,
            &device,
            &queue,
            &expected_a,
            &format!("{label}-a-scalar-fresh"),
        );
        assert_eq!(scalar_a, fresh_scalar_a);
        assert_ne!(scalar_a, a_pixels, "强度变化必须真实影响所绘几何");
        assert!(!actual.diagnostics().environment.cook_required);
        let c_request = source::request(3);
        let expected_c = source::synchronous(&c_request);
        let c_handle = harness.service.request(c_request).unwrap();
        assert!(b.cancel_requested());
        assert!(!harness.service.is_latest(&b));
        // 保留的真实旧Prepared A结果已经过期；检查权限后不得调用安装覆盖latest。
        let old_snapshot = actual.scene_snapshot().clone();
        let old_memory = actual.diagnostics().environment.memory;
        assert!(!install_latest(
            &harness.service,
            &mut actual,
            &a,
            &support::input(&a.asset)
        ));
        assert_eq!(actual.scene_snapshot(), &old_snapshot);
        assert_eq!(actual.diagnostics().environment.memory, old_memory);
        let after_cancel = frame::draw(&mut actual, &device, &queue, true);
        support::save(&format!("{label}-a-after-b-cancel"), "rgba", &after_cancel);
        assert_eq!(after_cancel, scalar_a);
        gate.release();
        let c = harness.result();
        source::compare(&c.asset, &expected_c);
        assert!(harness.service.is_latest(&c_handle));
        assert_eq!(c.asset.revision(), 3);
        assert_eq!(harness.service.diagnostics().submitted_jobs, 3);
        assert!(install_latest(&harness.service, &mut actual, &c, &scalar));
        assert_eq!(actual.scene_snapshot().environment, scalar);
        let before = actual.test_prepared_environment_outputs().unwrap();
        let no_render = frame::draw(&mut actual, &device, &queue, false);
        support::save(
            &format!("{label}-c-installed-no-render"),
            "rgba",
            &no_render,
        );
        let after = actual.test_prepared_environment_outputs().unwrap();
        assert_eq!(
            (&before.diffuse, &before.prefilter, &before.dfg),
            (&after.diffuse, &after.prefilter, &after.dfg)
        );
        assert!(
            !actual.diagnostics().environment.recorded
                && !actual.diagnostics().environment.cook_required
        );
        assert_eq!(actual.diagnostics().environment.source_uploaded_bytes, 0);
        drop(before);
        drop(after);
        let c_pixels = frame::ready(
            &mut actual,
            &device,
            &queue,
            &c.asset,
            &format!("{label}-c-ready"),
        );
        let mut fresh_c = support::renderer(&device, policy);
        fresh_c
            .install_prepared_environment(&expected_c, &scalar)
            .unwrap();
        let fresh_pixels = frame::ready(
            &mut fresh_c,
            &device,
            &queue,
            &expected_c,
            &format!("{label}-c-fresh"),
        );
        assert_eq!(c_pixels, fresh_pixels);
        let actual_outputs = actual.test_prepared_environment_outputs().unwrap();
        let expected_outputs = fresh_c.test_prepared_environment_outputs().unwrap();
        readback::compare(
            &actual_outputs,
            &expected_outputs,
            &device,
            &queue,
            &format!("{label}-c"),
        );
        support::report(
            &label,
            serde_json::json!({
                "source_sha256":source::SOURCE_SHA,"policy":format!("{policy:?}"),"active_during_worker":"A",
                "b_cancel_requested":b.cancel_requested(),"latest_prepared_revision":c.asset.revision(),
                "scalar_at_actual_install":scalar,"actual_environment":actual.diagnostics().environment,
                "payload_revision_change_only":true,"native_window_tested":false,
            }),
        );
        drop(actual_outputs);
        drop(expected_outputs);
        drop(actual);
        drop(fresh_a);
        drop(fresh_c);
        drop(a);
        drop(c);
        harness.drain();
        assert_eq!(harness.service.diagnostics().tracked_source_count, 0);
        assert_eq!(
            harness.service.diagnostics().tracked_live_bytes,
            ENVIRONMENT_PREPARATION_CONTROL_BYTES
        );
    }
}
