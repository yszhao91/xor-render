//! 未提交真实Compute、完成及全取消权威恢复均保持同mode；不伪置Ready。
use super::*;

#[test]
#[ignore = "真实GPU：Serial/Coop真实重复Cook、NoRender/最后scratch读者退款及全取消恢复"]
fn diffuse_dispatch_remains_fixed_through_replay_ready_and_recovery() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    for lanes in [1, 64] {
        let mut renderer = forced(&device, &scene, &assets, lanes);
        let account = renderer.scene.environment.test_budget();
        let first = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        mode(&renderer, lanes);
        let second = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        mode(&renderer, lanes);
        assert_eq!(renderer.diagnostics().environment.repeated_cooks, 1);
        assert!(!renderer.scene.environment.stats().ready);
        let actual = first.submit(&device, &queue);
        support::save_frame(&format!("e37-lanes{lanes}-repeat-first"), &actual);
        let empty = state::no_render(&mut renderer, &device, &queue);
        mode(&renderer, lanes);
        assert!(renderer.scene.environment.stats().ready);
        assert!(!renderer.diagnostics().environment.recorded);
        assert_eq!(
            renderer
                .diagnostics()
                .environment
                .memory
                .current_scratch_capacity_bytes,
            0
        );
        let current = renderer
            .scene
            .environment
            .stats()
            .memory
            .current_capacity_bytes;
        assert!(
            account.used_bytes() > current,
            "host-held实际CS读者仍持scratch"
        );
        drop(second);
        drop(renderer.upload_pool.begin(&device).unwrap());
        assert_eq!(account.used_bytes(), current);
        empty.submit(&device, &queue);
        let stable = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        mode(&renderer, lanes);
        assert_eq!(actual, stable);
        let ready_diag = renderer.diagnostics().environment.clone();
        assert!(ready_diag.ready && !ready_diag.cook_required && !ready_diag.dfg_cook_required);
        assert_eq!(
            (
                ready_diag.source_uploaded_bytes,
                ready_diag.params_uploaded_bytes,
                ready_diag.bindings_created
            ),
            (0, 0, 0)
        );
        let mut fresh = forced(&device, &scene, &assets, lanes);
        let expected = support::frame::encode(&mut fresh, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame(&format!("e37-lanes{lanes}-stable"), &stable);
        support::save_frame(&format!("e37-lanes{lanes}-fresh"), &expected);
        assert_eq!(actual, expected);
        drop(fresh);
        drop(renderer);
        assert_eq!(account.used_bytes(), 0);

        let mut cancelled_renderer = forced(&device, &scene, &assets, lanes);
        let cancelled =
            support::frame::encode(&mut cancelled_renderer, &device, &queue, [64, 64]).unwrap();
        mode(&cancelled_renderer, lanes);
        drop(cancelled);
        let begin = cancelled_renderer.upload_pool.begin(&device).unwrap();
        assert!(begin.scene_rebuild_required);
        drop(begin);
        state::no_render(&mut cancelled_renderer, &device, &queue).submit(&device, &queue);
        mode(&cancelled_renderer, lanes);
        assert!(!cancelled_renderer.scene.environment.stats().ready);
        assert!(cancelled_renderer
            .scene
            .environment
            .authoritative_rebuild_required());
        let recovered = support::frame::encode(&mut cancelled_renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        mode(&cancelled_renderer, lanes);
        let recovered_diag = cancelled_renderer.diagnostics().environment.clone();
        assert!(recovered_diag.cook_required && recovered_diag.dfg_cook_required);
        assert!(recovered_diag.source_uploaded_bytes > 0);
        support::save_frame(
            &format!("e37-lanes{lanes}-full-cancel-recovery"),
            &recovered,
        );
        assert_eq!(actual, recovered);
        state::settle(&mut cancelled_renderer, &device, &queue);
        mode(&cancelled_renderer, lanes);
        assert!(cancelled_renderer.scene.environment.stats().ready);
        support::save_report(
            &format!("e37-lanes{lanes}-lifecycle"),
            serde_json::json!({
                "requested_lanes":lanes,"ready":ready_diag,"recovered":recovered_diag,
                "final":cancelled_renderer.scene.environment.stats(),"actual_CS_and_last_owner":true,
            }),
        );
    }
}
