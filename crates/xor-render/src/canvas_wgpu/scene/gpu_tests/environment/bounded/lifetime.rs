//! 全取消恢复只信实际完整active；拒绝/重试必须真实保持旧图像与预算。
use super::*;
mod dfg_owner;

#[test]
#[ignore = "真实GPU：active A完整后pending B全取消与NoRender恢复，最终B等Immediate"]
fn all_cancelled_pending_source_recovers_without_trusting_unfinished_tuple() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.5; 3]), 1);
    let b = fixtures::analytic(1024, fixtures::Field::Direction, 2);
    let (scene, assets) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let actual_a = support::ready(&mut renderer, &device, &queue, &a, "e39-all-cancel-a-ready");
    support::set_source(&mut renderer, &b);
    let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(
        support::update(&renderer.diagnostics().environment).source_new_bytes,
        1024 * 512 * 8
    );
    drop(pending);
    let empty = support::no_render(&mut renderer, &device, &queue);
    assert!(!renderer.diagnostics().environment.recorded);
    assert!(!renderer.diagnostics().environment.cook_required);
    assert_eq!(renderer.diagnostics().environment.evaluation_count, 0);
    empty.submit(&device, &queue);
    let (resumed, diagnostics) =
        support::step(&mut renderer, &device, &queue, "e39-all-cancel-resume");
    let active = support::update(&diagnostics).active.as_ref().unwrap();
    assert_eq!(
        active.content_id,
        a.content_id(),
        "未完成B不能因重建被当完整环境发布"
    );
    support::frame::compare("e39-all-cancel-still-a", &resumed, &actual_a);
    let actual_b = support::ready(
        &mut renderer,
        &device,
        &queue,
        &b,
        "e39-all-cancel-b-complete",
    );
    let (scene_b, assets_b) = fixtures::scene(&b);
    let expected = support::immediate(&device, &queue, &scene_b, &assets_b);
    support::frame::compare("e39-all-cancel-b-immediate", &actual_b, &expected);
}
