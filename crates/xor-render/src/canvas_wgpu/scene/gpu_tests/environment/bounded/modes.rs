//! 非HDR切换和标量更新也需真实显示/参数完成，NoRender不能提前清public pending。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};

#[test]
#[ignore = "真实GPU：HDR→Preview/Disabled和Preview标量public pending遵循NoRender/实际参数Copy"]
fn non_hdr_changes_remain_pending_until_actual_visible_parameters_complete() {
    let (device, queue) = device(false);
    let a = fixtures::analytic(1024, fixtures::Field::Constant([0.5; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&a);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    support::ready(&mut renderer, &device, &queue, &a, "e39-modes-hdr-ready");
    assert!(!renderer.environment_update_pending());
    for (index, (mode, intensity)) in [
        (EnvironmentMode::Preview, 1.0),
        (EnvironmentMode::Disabled, 1.0),
        (EnvironmentMode::Preview, 1.0),
        (EnvironmentMode::Preview, 2.0),
    ]
    .into_iter()
    .enumerate()
    {
        let old_graph = renderer.scene.graph.environment_batch().cloned().unwrap();
        let old_params_id = renderer
            .scene
            .environment
            .binding_snapshot()
            .unwrap()
            .params
            .lease
            .id();
        assert_eq!(
            old_graph.active_parameters_allocation_id,
            Some(old_params_id)
        );
        let input = CanvasSceneEnvironment {
            mode,
            intensity,
            ..Default::default()
        };
        assert!(renderer.set_environment(&input).unwrap());
        scene.environment = input;
        assert!(renderer.environment_update_pending());
        let empty = support::no_render(&mut renderer, &device, &queue);
        let diagnostics = &renderer.diagnostics().environment;
        assert!(!diagnostics.recorded && !diagnostics.cook_required);
        assert_eq!(support::update(diagnostics).parameters_new_bytes, 0);
        assert!(
            renderer.environment_update_pending(),
            "空帧未显示新mode/标量"
        );
        empty.submit(&device, &queue);
        assert!(renderer.environment_update_pending());
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let current_graph = renderer.scene.graph.environment_batch().cloned().unwrap();
        assert_eq!(
            current_graph.active_version_id, 0,
            "Preview/Disabled使用真实fallback版本"
        );
        if index > 0 {
            assert_eq!(old_graph.active_version_id, current_graph.active_version_id);
        }
        assert_ne!(
            current_graph.active_parameters_allocation_id,
            old_graph.active_parameters_allocation_id
        );
        let current_params_id = renderer
            .scene
            .environment
            .binding_snapshot()
            .unwrap()
            .params
            .lease
            .id();
        assert_eq!(
            current_graph.active_parameters_allocation_id,
            Some(current_params_id)
        );
        assert_eq!(
            Some(current_graph),
            renderer.scene.environment.graph_batch_plan(),
            "fallback多次COW参数必须与真实绑定一致，不能复用source0旧节点"
        );
        assert_eq!(
            support::update(&renderer.diagnostics().environment).parameters_new_bytes,
            64
        );
        assert!(
            renderer.environment_update_pending(),
            "真实参数Copy未提交不能当完成"
        );
        let capture = actual.submit(&device, &queue);
        super::super::state::settle(&mut renderer, &device, &queue);
        assert!(!renderer.environment_update_pending());
        let expected = support::immediate(&device, &queue, &scene, &assets);
        support::frame::compare(&format!("e39-modes-{index}-immediate"), &capture, &expected);
    }
}
