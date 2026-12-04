//! Source/Params的实际重放独立于Cook；NoRender不能替Compute尝试宣布完成。
use super::*;
mod rhi;

#[test]
#[ignore = "真实GPU：生产Source原encoder取消，NoRender完成旧Copy后actual继续Cook"]
fn production_source_cancelled_and_no_render_replay_advances_real_candidate() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    assert!(renderer.environment_update_pending());
    let original = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let original_diagnostics = renderer.diagnostics().environment.clone();
    assert_eq!(original_diagnostics.recipe_count, 0);
    assert_eq!(
        support::update(&original_diagnostics).source_new_bytes,
        1024 * 512 * 8
    );
    let held = support::no_render(&mut renderer, &device, &queue);
    drop(original);
    let actual_no_render = support::no_render(&mut renderer, &device, &queue);
    let empty = renderer.diagnostics().environment.clone();
    assert!(!empty.recorded && !empty.cook_required);
    assert_eq!((empty.recipe_count, empty.evaluation_count), (0, 0));
    assert_eq!(support::update(&empty).source_new_bytes, 0);
    assert_eq!(
        support::update(&empty).source_replayed_bytes,
        1024 * 512 * 8
    );
    assert!(
        renderer.environment_update_pending(),
        "空帧不得清HDR完整发布请求"
    );
    actual_no_render.submit(&device, &queue);
    drop(held);
    let (_, resumed) = support::step(
        &mut renderer,
        &device,
        &queue,
        "e39-source-replay-resume-cook",
    );
    assert_eq!(support::update(&resumed).completed_source_rows, 512);
    assert_eq!(support::update(&resumed).source_new_bytes, 0);
    assert!(
        resumed.evaluation_count > 0,
        "来源回执应由实际重放完成并继续Cook"
    );
    let actual = support::ready(
        &mut renderer,
        &device,
        &queue,
        &asset,
        "e39-source-replay-complete",
    );
    let expected = support::immediate(&device, &queue, &scene, &assets);
    support::frame::compare("e39-source-replay-final-immediate", &actual, &expected);
    assert!(!renderer.environment_update_pending());
}

#[test]
#[ignore = "真实GPU：Cook原encoder取消，NoRender重放不推进Cook，actual帧重试同range"]
fn cancelled_cook_is_retried_after_no_render_without_false_progress() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let (scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let (_, source) = support::step(&mut renderer, &device, &queue, "e39-cook-cancel-source");
    assert_eq!(source.evaluation_count, 0);
    let original = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let original_diagnostics = renderer.diagnostics().environment.clone();
    assert!(original_diagnostics.evaluation_count > 0);
    let prefix = support::update(&original_diagnostics).completed_recipes;
    let held_no_render = support::no_render(&mut renderer, &device, &queue);
    drop(original);
    let actual_no_render = support::no_render(&mut renderer, &device, &queue);
    let no_render_diagnostics = renderer.diagnostics().environment.clone();
    assert!(!no_render_diagnostics.recorded);
    assert!(!no_render_diagnostics.cook_required);
    assert_eq!(
        (
            no_render_diagnostics.recipe_count,
            no_render_diagnostics.evaluation_count
        ),
        (0, 0)
    );
    actual_no_render.submit(&device, &queue);
    drop(held_no_render);
    let (retried, diagnostics) =
        support::step(&mut renderer, &device, &queue, "e39-cook-cancel-retry");
    assert_eq!(
        support::update(&diagnostics).completed_recipes,
        prefix,
        "NoRender仅执行Copy，不能完成被取消的Cook"
    );
    assert_eq!(diagnostics.recipe_count, original_diagnostics.recipe_count);
    assert_eq!(
        diagnostics.evaluation_count,
        original_diagnostics.evaluation_count
    );
    assert_eq!(support::update(&diagnostics).source_new_bytes, 0);
    assert!(!diagnostics.ready);
    super::super::support::save_frame("e39-cook-cancel-retried-pending", &retried);
    let actual = support::ready(
        &mut renderer,
        &device,
        &queue,
        &asset,
        "e39-cook-cancel-complete",
    );
    let expected = support::immediate(&device, &queue, &scene, &assets);
    support::frame::compare("e39-cook-cancel-final-immediate", &actual, &expected);
}
