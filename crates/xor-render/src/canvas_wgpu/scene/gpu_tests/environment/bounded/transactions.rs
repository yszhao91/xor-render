//! C延期不得阻断B；其它域整帧拒绝不得提前发布环境或消费候选预留。
use super::*;
mod maximum;

#[test]
#[ignore = "真实GPU：C因为A+B存活暂占延期，B继续真实Cook且C最终正确发布"]
fn deferred_c_keeps_b_progressing_without_reducing_budget() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.25; 3]), 1);
    let b = fixtures::analytic(1024, fixtures::Field::Constant([1.0; 3]), 2);
    let c = fixtures::analytic(1024, fixtures::Field::Constant([2.0; 3]), 3);
    let (scene, assets) = fixtures::scene(&a);
    let mut config = support::config();
    config.environment_budget_bytes = 20 * 1024 * 1024;
    let mut renderer = support::renderer(&device, &scene, &assets, config);
    let actual_a = support::ready(&mut renderer, &device, &queue, &a, "e39-deferred-a");
    support::set_source(&mut renderer, &b);
    support::step(&mut renderer, &device, &queue, "e39-deferred-b-source");
    support::set_source(&mut renderer, &c);
    let (pending_c, first) = support::step(&mut renderer, &device, &queue, "e39-deferred-c-first");
    let update = support::update(&first);
    assert_eq!(update.request_status, EnvironmentRequestStatus::Deferred);
    assert_eq!(
        update.candidate.as_ref().unwrap().content_id,
        b.content_id()
    );
    assert_eq!(update.desired.as_ref().unwrap().content_id, c.content_id());
    assert_eq!(update.active.as_ref().unwrap().content_id, a.content_id());
    assert!(first.evaluation_count > 0, "C延期同帧仍须提交B合法Cook批");
    support::frame::compare("e39-deferred-c-still-a", &pending_c, &actual_a);
    assert_eq!(first.memory.budget_bytes, 20 * 1024 * 1024);
    let actual_c = support::ready(
        &mut renderer,
        &device,
        &queue,
        &c,
        "e39-deferred-eventual-c",
    );
    let (scene_c, assets_c) = fixtures::scene(&c);
    let expected_c = support::immediate(&device, &queue, &scene_c, &assets_c);
    support::frame::compare("e39-deferred-final-c", &actual_c, &expected_c);
}

#[test]
#[ignore = "真实GPU：目标域拒绝发生ENV候选提交前，旧binding/资源/预算保持"]
fn whole_frame_target_refusal_preserves_active_and_candidate_owner() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.5; 3]), 1);
    let b = fixtures::analytic(1024, fixtures::Field::Direction, 2);
    let (scene, assets) = fixtures::scene(&a);
    let mut config = support::config();
    config.target_budget_bytes = 65536;
    let mut renderer = support::renderer(&device, &scene, &assets, config);
    support::ready(&mut renderer, &device, &queue, &a, "e39-rejection-a");
    support::set_source(&mut renderer, &b);
    support::step(&mut renderer, &device, &queue, "e39-rejection-b-source");
    let old = super::super::state::Frozen::new(&renderer);
    let error = support::frame::encode(&mut renderer, &device, &queue, [128, 128])
        .err()
        .unwrap();
    assert!(matches!(
        error,
        CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "生产帧附件",
            ..
        }
    ));
    old.assert_unchanged(&renderer);
    drop(old);
    let actual = support::ready(&mut renderer, &device, &queue, &b, "e39-rejection-retry");
    let (scene_b, assets_b) = fixtures::scene(&b);
    let expected = support::immediate(&device, &queue, &scene_b, &assets_b);
    support::frame::compare("e39-rejection-final-b", &actual, &expected);
}
