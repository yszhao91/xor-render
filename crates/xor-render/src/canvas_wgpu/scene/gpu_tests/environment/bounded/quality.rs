//! 真实FS先保持完整A，最后完整B逐字节对照同Device/同mode/同画质Immediate。
use super::*;

#[test]
#[ignore = "真实GPU：Bounded冷源与更新保持旧active，完整质量相等Immediate"]
fn cold_and_replacement_keep_active_until_complete_and_match_immediate() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.25, 0.5, 1.0]), 1);
    let b = fixtures::analytic(1024, fixtures::Field::Direction, 2);
    let (scene_a, assets_a) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene_a, &assets_a, support::config());
    assert!(renderer.environment_update_pending());
    let first = support::step(&mut renderer, &device, &queue, "e39-cold-source");
    assert!(!first.1.ready);
    assert!(support::update(&first.1).active.is_none());
    assert!(support::update(&first.1).candidate.is_some());
    assert_eq!(first.1.recipe_count, 0, "源行与Cook必须分离");
    assert_eq!(first.1.evaluation_count, 0);
    assert_eq!(support::update(&first.1).source_new_bytes, 1024 * 512 * 8);
    assert!(renderer.environment_update_pending());
    let actual_a = support::ready(&mut renderer, &device, &queue, &a, "e39-cold-a");
    let immediate_a = support::immediate(&device, &queue, &scene_a, &assets_a);
    support::frame::compare("e39-cold-a-complete", &actual_a, &immediate_a);
    assert!(!renderer.environment_update_pending());

    support::set_source(&mut renderer, &b);
    assert!(renderer.environment_update_pending());
    let mut unfinished_frames = 0;
    let mut completed_b = None;
    for index in 0..512 {
        let (capture, diagnostics) = support::step(
            &mut renderer,
            &device,
            &queue,
            &format!("e39-replacement-b-{index}"),
        );
        let active = support::update(&diagnostics).active.as_ref().unwrap();
        if active.content_id == b.content_id() {
            assert!(diagnostics.ready);
            completed_b = Some(capture);
            break;
        }
        assert_eq!(active.content_id, a.content_id());
        support::frame::compare(
            &format!("e39-pending-b-still-a-{index}"),
            &capture,
            &actual_a,
        );
        unfinished_frames += 1;
    }
    assert!(
        unfinished_frames > 1,
        "必须观察实际跨帧更新，不能仅一次完整Cook"
    );
    let (scene_b, assets_b) = fixtures::scene(&b);
    let (expected_b, expected_outputs) =
        support::immediate_outputs(&device, &queue, &scene_b, &assets_b);
    let completed_b = completed_b.expect("Bounded B应实际完成");
    support::frame::compare("e39-final-b-immediate", &completed_b, &expected_b);
    let actual_outputs = renderer.scene.environment.test_outputs().unwrap();
    support::compare_derived(
        &actual_outputs,
        &expected_outputs,
        &device,
        &queue,
        "e39-default-all-derived",
    );
    assert_ne!(completed_b, actual_a, "输入B必须真实改变生产图像");
    let (_, stable) = support::step(&mut renderer, &device, &queue, "e39-complete-b-stable");
    assert_eq!(
        (
            stable.recipe_count,
            stable.evaluation_count,
            stable.source_uploaded_bytes,
            stable.params_uploaded_bytes,
            stable.bindings_created
        ),
        (0, 0, 0, 0, 0)
    );
    assert!(!renderer.environment_update_pending());
}

#[test]
#[ignore = "真实GPU：最大4096源真实高亮变化B，全部派生面/mip/DFG和Immediate逐bit相同"]
fn maximum_source_replacement_matches_all_immediate_derived_texels() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.25; 3]), 1);
    let b = fixtures::analytic(
        4096,
        fixtures::Field::Gaussian {
            direction: [0.0, 0.0, 1.0],
            sigma: 0.05,
        },
        2,
    );
    let (scene, assets) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    let actual_a = support::ready(&mut renderer, &device, &queue, &a, "e39-max-a-ready");
    support::set_source(&mut renderer, &b);
    let (first, source) = support::step(&mut renderer, &device, &queue, "e39-max-b-first-source");
    assert_eq!(support::update(&source).source_new_bytes, 8_388_608);
    assert_eq!(source.evaluation_count, 0);
    support::frame::compare("e39-max-b-first-still-a", &first, &actual_a);
    let actual_b = support::ready(&mut renderer, &device, &queue, &b, "e39-max-b-complete");
    let actual_outputs = renderer.scene.environment.test_outputs().unwrap();
    let (scene_b, assets_b) = fixtures::scene(&b);
    let (expected_b, expected_outputs) =
        support::immediate_outputs(&device, &queue, &scene_b, &assets_b);
    support::frame::compare("e39-max-final-b-immediate", &actual_b, &expected_b);
    assert_ne!(actual_a, actual_b, "最大B必须真实改变生产FS图像");
    support::compare_derived(
        &actual_outputs,
        &expected_outputs,
        &device,
        &queue,
        "e39-max-all-derived",
    );
}
