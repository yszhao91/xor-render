//! 只读参考与普通选择分离，作者反馈/预览不参与参考前景。
use super::*;
#[test]
fn readonly_reference_uses_authored_surface_but_never_its_visual_feedback_or_proxy() {
    let camera = camera(40.);
    let mut authored = sphere(5.);
    authored.selectable = false;
    let mut feedback = sphere(8.);
    feedback.id = "draft-preview".into();
    feedback.interaction_role = crate::canvas_scene::CanvasInteractionRole::VisualFeedback;
    let mut proxy = sphere(9.);
    proxy.id = "gizmo-proxy".into();
    proxy.interaction_role = crate::canvas_scene::CanvasInteractionRole::SelectionProxy;
    for reverse in [false, true] {
        let mut objects = vec![mesh(0.), authored.clone(), feedback.clone(), proxy.clone()];
        if reverse {
            objects.reverse();
        }
        let scene = CanvasSceneSnapshot {
            objects,
            ..Default::default()
        };
        let old = front_surface_target(camera, &scene, [0.5, 0.5], 1.);
        assert_eq!(old.picked_object_id.as_deref(), Some("sphere"));
        assert!(
            old.pointer_surface_blocked_reason.is_some(),
            "普通编辑仍保只读阻挡"
        );
        let (reference, _) =
            front_surface_target_with_reference(camera, &scene, [0.5, 0.5], 1., None, true, None);
        assert_eq!(reference.picked_object_id.as_deref(), Some("sphere"));
        assert!(reference.pointer_surface_blocked_reason.is_none());
        assert!(!reference.selection_requested);
    }
}

#[test]
fn imported_author_pick_triangles_keep_cpu_click_hover_and_semantic_target() {
    let mut camera = camera(40.);
    let mut imported = mesh(0.);
    imported.mesh_asset = Some("installed:source".into());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![imported],
        ..Default::default()
    };
    let pointer = semantic_target_position(camera, &scene, "mesh", 1.).unwrap();
    assert_eq!(
        ordinary(camera, &scene, pointer)
            .picked_object_id
            .as_deref(),
        Some("mesh")
    );
    let hover = SceneInteractionController::default().handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::Navigate,
        &[CanvasPointerInput {
            phase: CanvasPointerPhase::Move,
            button: None,
            normalized_x: pointer[0],
            normalized_y: pointer[1],
            delta_x: 0.,
            delta_y: 0.,
            modifiers: Default::default(),
        }],
        1.,
    );
    assert!(hover.hover_requested);
    assert_eq!(hover.hovered_object_id.as_deref(), Some("mesh"));
    // HEAD既有合同：资源shape不是真实网格，不带作者pick几何的旧CPU入口仍无资格。
    // 本轮仅reference入口接了已提交资产BVH，不能据此宣称普通CPU导入网格已覆盖。
    scene.objects[0].pick_triangles = std::sync::Arc::new(Vec::new());
    assert!(ordinary(camera, &scene, pointer).picked_object_id.is_none());
    assert!(semantic_target_position(camera, &scene, "mesh", 1.).is_none());
}
