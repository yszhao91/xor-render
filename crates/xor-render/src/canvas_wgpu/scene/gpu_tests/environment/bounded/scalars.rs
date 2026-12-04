//! B等待时A的旋转/强度独立COW；B最后必须采用最新标量且旧参数最后owner退费。
use super::*;

#[test]
#[ignore = "真实GPU：等待B的active参数COW/原取消重放/最后owner及B最新标量发布"]
fn pending_b_preserves_active_scalar_copy_proof_and_publishes_latest_parameters() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Direction, 1);
    let b = fixtures::analytic(1024, fixtures::Field::Constant([2.0, 1.0, 0.5]), 2);
    let (mut scene_a, assets_a) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene_a, &assets_a, support::config());
    let old_image = support::ready(&mut renderer, &device, &queue, &a, "e39-scalar-a-ready");
    let old = renderer.scene.environment.test_outputs().unwrap();
    let budget = renderer.scene.environment.test_budget();
    support::set_source(&mut renderer, &b);
    support::step(&mut renderer, &device, &queue, "e39-scalar-b-source");
    let old_graph = renderer.scene.graph.environment_batch().cloned().unwrap();
    assert_eq!(
        old_graph.active_parameters_allocation_id,
        Some(old.params.lease.id())
    );
    let input = crate::canvas_scene::CanvasSceneEnvironment {
        intensity: 2.0,
        rotation_xyzw: [0.0, 0.5_f32.sqrt(), 0.0, 0.5_f32.sqrt()],
        ..scene_a.environment.clone()
    };
    renderer.set_environment(&input).unwrap();
    scene_a.environment = input.clone();
    let scalar = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let scalar_diagnostics = renderer.diagnostics().environment.clone();
    assert_eq!(
        support::update(&scalar_diagnostics).parameters_new_bytes,
        64
    );
    assert_eq!(support::update(&scalar_diagnostics).source_new_bytes, 0);
    let current = renderer.scene.environment.test_outputs().unwrap();
    let current_graph = renderer.scene.graph.environment_batch().cloned().unwrap();
    assert_eq!(current_graph.active_version_id, old_graph.active_version_id);
    assert_ne!(
        current_graph.active_parameters_allocation_id,
        old_graph.active_parameters_allocation_id
    );
    assert_eq!(
        current_graph.active_parameters_allocation_id,
        Some(current.params.lease.id())
    );
    assert_eq!(
        Some(current_graph),
        renderer.scene.environment.graph_batch_plan(),
        "当前帧图必须采用真实COW参数allocation，而非仅source版本身份"
    );
    assert_ne!(old.params.buffer, current.params.buffer);
    assert!(!old.params.lease.same_allocation(&current.params.lease));
    for (old, new) in [
        (&old.diffuse, &current.diffuse),
        (&old.prefilter, &current.prefilter),
        (&old.dfg, &current.dfg),
    ] {
        assert_eq!(old.texture, new.texture);
        assert!(old.lease.same_allocation(&new.lease));
    }
    let held = support::no_render(&mut renderer, &device, &queue);
    drop(scalar);
    let empty = support::no_render(&mut renderer, &device, &queue);
    assert_eq!(
        support::update(&renderer.diagnostics().environment).parameters_replayed_bytes,
        64
    );
    assert!(!renderer.diagnostics().environment.cook_required);
    empty.submit(&device, &queue);
    drop(held);
    let (actual_a, diagnostics) = support::step(
        &mut renderer,
        &device,
        &queue,
        "e39-scalar-active-after-replay",
    );
    assert_eq!(
        support::update(&diagnostics)
            .active
            .as_ref()
            .unwrap()
            .content_id,
        a.content_id()
    );
    let expected_a = support::immediate(&device, &queue, &scene_a, &assets_a);
    support::frame::compare("e39-scalar-a-updated-immediate", &actual_a, &expected_a);
    assert_ne!(actual_a, old_image);
    assert_eq!(
        support::update(&diagnostics).parameters_new_bytes,
        0,
        "NoRender实际重放已完成COW，不应再次初始化同一active参数"
    );
    drop(renderer.upload_pool.begin(&device).unwrap());
    let retained = budget.used_bytes();
    drop(old);
    assert_eq!(
        budget.used_bytes(),
        retained - 64,
        "旧参数在最后配对observer释放时精确退费"
    );
    drop(current);
    let actual_b = support::ready(&mut renderer, &device, &queue, &b, "e39-scalar-b-complete");
    let (mut scene_b, assets_b) = fixtures::scene(&b);
    scene_b.environment = input;
    let expected_b = support::immediate(&device, &queue, &scene_b, &assets_b);
    support::frame::compare("e39-scalar-b-latest-immediate", &actual_b, &expected_b);
}
