//! 未force的真实设备直接执行生产策略；不以枚举Default或实验开关代替验收。
use super::*;
use crate::production::RenderAssetSnapshot;

#[test]
#[ignore = "真实GPU：R20未force四个实际caps的冷→Ready/重放/取消恢复和同Device显式参考"]
fn unforced_production_policy_stays_fixed_through_ready_replay_and_recovery() {
    let asset = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    for case in cases() {
        verify(case, &scene, &assets);
    }
}

fn verify(case: Case, scene: &CanvasSceneSnapshot, assets: &RenderAssetSnapshot) {
    let (device, queue) = device_with_limits(false, Some(case.limits.clone()));
    assert_eq!(device.limits(), case.limits);
    let config = support::config();
    let mut renderer = support::renderer_unforced(&device, scene, assets, config);
    let account = renderer.scene.environment.test_budget();
    assert_eq!(account.used_bytes(), 0);
    assert!(renderer.scene.environment.test_bank().is_none());
    assert!(renderer.scene.environment.test_outputs().is_none());
    let first = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    mode(&renderer, case.lanes);
    let cold = renderer.diagnostics().environment.clone();
    assert!(cold.cook_required && cold.dfg_cook_required && cold.supported_cook);
    assert_eq!(cold.recipe_count, case.recipe_count);
    assert_eq!(cold.evaluation_count, 92_804_600);
    assert_eq!(
        (cold.source_uploaded_bytes, cold.params_uploaded_bytes),
        (256, 64)
    );
    let second = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    mode(&renderer, case.lanes);
    assert_eq!(renderer.diagnostics().environment.repeated_cooks, 1);
    assert!(!renderer.scene.environment.stats().ready);
    let actual = first.submit(&device, &queue);
    support::save_frame(&format!("e20-policy-{}-cold", case.name), &actual);
    let empty = state::no_render(&mut renderer, &device, &queue);
    mode(&renderer, case.lanes);
    assert!(!renderer.diagnostics().environment.recorded);
    assert!(renderer.scene.environment.stats().ready);
    assert_eq!(
        renderer
            .scene
            .environment
            .stats()
            .memory
            .current_scratch_capacity_bytes,
        0
    );
    assert!(
        account.used_bytes() > 4_374_576 + 120,
        "未提交第二Cook仍是真实scratch读者"
    );
    drop(second);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(account.used_bytes(), 4_374_576 + 120);
    empty.submit(&device, &queue);
    let stable = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    mode(&renderer, case.lanes);
    let ready = renderer.diagnostics().environment.clone();
    assert!(ready.ready && !ready.cook_required && !ready.dfg_cook_required);
    assert_eq!(
        (
            ready.source_uploaded_bytes,
            ready.params_uploaded_bytes,
            ready.bindings_created
        ),
        (0, 0, 0)
    );
    assert_eq!(actual, stable);
    let mut reference = forced(&device, scene, assets, config, case.lanes);
    let expected = support::frame::encode(&mut reference, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    mode(&reference, case.lanes);
    support::save_frame(&format!("e20-policy-{}-stable", case.name), &stable);
    support::save_frame(
        &format!("e20-policy-{}-explicit-reference", case.name),
        &expected,
    );
    assert_eq!(actual, expected);
    drop(reference);
    drop(renderer);
    assert_eq!(account.used_bytes(), 0);

    let mut recovering = support::renderer_unforced(&device, scene, assets, config);
    let recovery_account = recovering.scene.environment.test_budget();
    let cancelled = support::frame::encode(&mut recovering, &device, &queue, [64, 64]).unwrap();
    mode(&recovering, case.lanes);
    drop(cancelled);
    let begin = recovering.upload_pool.begin(&device).unwrap();
    assert!(begin.scene_rebuild_required);
    drop(begin);
    state::no_render(&mut recovering, &device, &queue).submit(&device, &queue);
    mode(&recovering, case.lanes);
    assert!(!recovering.diagnostics().environment.recorded);
    assert!(!recovering.scene.environment.stats().ready);
    assert!(recovering
        .scene
        .environment
        .authoritative_rebuild_required());
    let snapshot = state::Frozen::environment_only(&recovering);
    let old_diagnostics = recovering.diagnostics().clone();
    let blocker = recovery_account
        .reserve(recovery_account.limit_bytes() - recovery_account.used_bytes())
        .unwrap();
    let charged = recovery_account.used_bytes();
    for _ in 0..2 {
        let error = match support::frame::encode(&mut recovering, &device, &queue, [64, 64]) {
            Err(error) => error,
            Ok(_) => panic!("环境预算拒绝必须在权威reset之前"),
        };
        assert!(matches!(
            error,
            CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "环境照明资源",
                ..
            }
        ));
        assert_eq!(recovery_account.used_bytes(), charged);
        assert_eq!(recovering.diagnostics(), &old_diagnostics);
        mode(&recovering, case.lanes);
        assert!(!recovering.scene.environment.stats().ready);
        assert!(recovering
            .scene
            .environment
            .authoritative_rebuild_required());
    }
    drop(blocker);
    snapshot.assert_unchanged(&recovering);
    drop(snapshot);
    let recovered = support::frame::encode(&mut recovering, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    mode(&recovering, case.lanes);
    let recovered_diag = recovering.diagnostics().environment.clone();
    assert!(recovered_diag.cook_required && recovered_diag.dfg_cook_required);
    assert_eq!(
        (
            recovered_diag.source_uploaded_bytes,
            recovered_diag.params_uploaded_bytes
        ),
        (256, 64)
    );
    support::save_frame(
        &format!("e20-policy-{}-full-cancel-recovery", case.name),
        &recovered,
    );
    assert_eq!(actual, recovered);
    state::settle(&mut recovering, &device, &queue);
    mode(&recovering, case.lanes);
    assert!(recovering.scene.environment.stats().ready);
    assert_eq!(recovery_account.used_bytes(), 4_374_576 + 120);
    support::save_report(
        &format!("e20-policy-{}-lifecycle", case.name),
        serde_json::json!({
            "actual_device_limits":format!("{:?}", device.limits()),"production_policy":"Auto64WhenCookSupportedElseSerial",
            "no_force_on_production_renderer":true,"expected_lanes":case.lanes,"cold":cold,"ready":ready,
            "recovered":recovered_diag,"final":recovering.scene.environment.stats(),
            "same_device_explicit_reference":true,"logical_capacity_not_vram":true,
        }),
    );
    drop(recovering);
    assert_eq!(recovery_account.used_bytes(), 0);
}
