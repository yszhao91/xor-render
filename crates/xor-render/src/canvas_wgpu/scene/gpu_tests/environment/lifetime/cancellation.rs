//! 全取消后的空帧不能误ack环境；两次额度拒绝须在reset前保留所有旧拥有者。
use super::*;

#[test]
#[ignore = "真实GPU：全取消/NoRender/两次budget拒绝/同revision权威源重传与完整Cook恢复"]
fn cancelled_cook_no_render_and_repeated_rejection_preserve_authoritative_rebuild() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0, 10.0, 0.25]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let account = renderer.scene.environment.test_budget();
    let cancelled = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert!(!renderer.scene.environment.stats().ready);
    drop(cancelled);
    let frame = renderer.upload_pool.begin(&device).unwrap();
    assert!(frame.scene_rebuild_required);
    drop(frame);
    let empty = state::no_render(&mut renderer, &device, &queue);
    assert!(!renderer.diagnostics().environment.cook_required);
    assert_eq!(renderer.diagnostics().environment.bindings_created, 0);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
    drop(empty);
    drop(renderer.upload_pool.begin(&device).unwrap());
    let snapshot = state::Frozen::environment_only(&renderer);
    let blocker = account
        .reserve(account.limit_bytes() - account.used_bytes())
        .unwrap();
    let fully_charged = account.used_bytes();
    for _ in 0..2 {
        let error = match support::frame::encode(&mut renderer, &device, &queue, [64, 64]) {
            Err(error) => error,
            Ok(_) => panic!("环境额度耗尽必须在reset之前拒绝"),
        };
        assert!(matches!(
            error,
            CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "环境照明资源",
                ..
            }
        ));
        // 临时blocker本身的费用有意保留；Frozen只比较原句柄/同分配凭证。
        assert_eq!(account.used_bytes(), fully_charged);
        assert!(!renderer.scene.environment.stats().ready);
    }
    drop(blocker);
    snapshot.assert_unchanged(&renderer);
    drop(snapshot);
    let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    assert!(renderer.diagnostics().environment.cook_required);
    assert!(
        renderer.diagnostics().environment.dfg_cook_required,
        "未Ready共享DFG不能误当已完成"
    );
    assert!(
        renderer.diagnostics().environment.source_uploaded_bytes > 0,
        "同revision仍需写权威原half源"
    );
    let expected = state::fresh(&device, &queue, &scene, &assets, support::config());
    support::save_frame("e36-all-cancel-retry", &actual);
    support::save_frame("e36-all-cancel-fresh", &expected);
    assert_eq!(actual, expected);
    state::settle(&mut renderer, &device, &queue);
    let stable = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e36-all-cancel-stable", &stable);
    assert_eq!(actual, stable);
    assert_eq!(renderer.diagnostics().environment.source_uploaded_bytes, 0);
    assert!(!renderer.diagnostics().environment.cook_required);
}
