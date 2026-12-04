//! Cook提交完成、取消、热更新和真实纯读/Copy分离；不以token替代最后Drop。
use super::*;
mod cancellation;
mod projection_leases;
mod reads;

#[test]
#[ignore = "真实GPU：两个未Ready encoder实际重Cook，A完成不能免除host-held B scratch"]
fn repeated_cook_completion_does_not_retire_unsubmitted_reader() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(8, fixtures::Field::Constant([2.0; 3]), 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let account = renderer.scene.environment.test_budget();
    let first = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert!(!renderer.scene.environment.stats().ready);
    let second = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let encoded = renderer.diagnostics().environment.clone();
    assert!(encoded.cook_required && encoded.dfg_cook_required);
    assert_eq!(
        encoded.repeated_cooks, 1,
        "共两个实际Cook，重复次数不含首个"
    );
    assert!(!renderer.scene.environment.stats().ready);
    let actual = first.submit(&device, &queue);
    support::save_frame("e36-repeat-cook-first-completed", &actual);
    let empty = state::no_render(&mut renderer, &device, &queue);
    assert_eq!(renderer.upload_pool.test_last_read_resource_count(), 0);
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
    let current = renderer
        .scene
        .environment
        .stats()
        .memory
        .current_capacity_bytes;
    assert!(
        account.used_bytes() > current,
        "B真实CS依赖仍host-held，不能凭A完成退款"
    );
    drop(second);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(
        account.used_bytes(),
        current,
        "NoRender不能继承旧scratch纯读"
    );
    drop(renderer);
    assert_eq!(account.used_bytes(), 0, "空host只继承B的普通帧Uniform复制");
    drop(empty);
    assert_eq!(account.used_bytes(), 0);
}

#[test]
#[ignore = "真实GPU：A晚于B编码但按编码序submit，两个实际HDR各自匹配权威fresh"]
fn deferred_source_encoders_keep_each_cooked_version_and_frame_snapshot() {
    let (device, queue) = device(false);
    let first = fixtures::analytic(8, fixtures::Field::Constant([0.25, 2.0, 10.0]), 1);
    let (first_scene, first_assets) = fixtures::scene(&first);
    let mut renderer = support::renderer(&device, &first_scene, &first_assets, support::config());
    let first_pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let second = fixtures::analytic(8, fixtures::Field::Constant([2.0, 10.0, 0.25]), 2);
    let (second_scene, second_assets) = fixtures::scene(&second);
    renderer.set_assets(&second_assets);
    renderer.set_scene(&second_scene);
    let second_pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert!(renderer.diagnostics().environment.cook_required);
    // 两个版本都已发布CPU/GPU句柄后才提交A；按本池编码顺序提交，避免破坏队列合同。
    let a = first_pending.submit(&device, &queue);
    let b = second_pending.submit(&device, &queue);
    let expected_a = state::fresh(
        &device,
        &queue,
        &first_scene,
        &first_assets,
        support::config(),
    );
    let expected_b = state::fresh(
        &device,
        &queue,
        &second_scene,
        &second_assets,
        support::config(),
    );
    for (label, actual, expected) in [
        ("e36-deferred-source-A", &a, &expected_a),
        ("e36-deferred-source-B", &b, &expected_b),
    ] {
        support::save_frame(label, actual);
        support::save_frame(&format!("{label}-fresh"), expected);
        assert_eq!(actual, expected);
    }
    assert_ne!(a, b, "不同源必须实际改变Fragment/HDR");
}
