//! 只验证生产交互/状态数学；GPU画质与原生窗口仍由整批专项验收。
use super::*;
use crate::{
    canvas::{CanvasPointerButton, CanvasPointerPhase, PhysicalCanvasRect},
    canvas_scene::{CanvasLayerMask, CanvasSceneObject, CanvasSceneShape, CanvasStandardView},
};
fn request(id: &str, mask: u32) -> RenderCanvasRequest {
    let mut orbit = OrbitCamera::default();
    orbit.standard_view(CanvasStandardView::Front);
    let camera = CanvasSceneCamera {
        cull_mask: CanvasLayerMask::from_bits(mask),
        ..orbit.scene_camera()
    };
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: id.to_owned(),
        rect: PhysicalCanvasRect::new(0, 0, 400, 300),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera,
            cut_revision: 0,
        }),
    }
}
fn input(
    phase: CanvasPointerPhase,
    pointer: [f32; 2],
    button: CanvasPointerButton,
) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(button),
        normalized_x: pointer[0],
        normalized_y: pointer[1],
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}
#[test]
fn independent_view_masks_control_pick_box_and_semantic_without_snapshot_override() {
    let mut object = CanvasSceneObject::new("high", CanvasSceneShape::Cube);
    object.layers = CanvasLayerMask::from_bits(0x80000000);
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        camera: Some(request("author", 0).view_camera.unwrap().camera),
        ..Default::default()
    };
    for (mask, expected) in [(0x80000000, true), (1, false)] {
        let req = request("view", mask);
        let parsed = ViewCamera::from_scene(req.view_camera.unwrap().camera, [400, 300]).unwrap();
        let pointer = parsed.project_world([0.0; 3]).unwrap();
        let mut nav = ViewNavigation::new(parsed);
        let mut controller = SceneInteractionController::default();
        let picked = controller.handle_inputs(
            &mut nav,
            &scene,
            CanvasGizmoMode::Hidden,
            CanvasInteractionMode::Navigate,
            &[input(
                CanvasPointerPhase::Click,
                pointer,
                CanvasPointerButton::Left,
            )],
            4.0 / 3.0,
        );
        assert_eq!(picked.picked_object_id.as_deref() == Some("high"), expected);
        assert_eq!(
            crate::canvas_wgpu::interaction::semantic_target_position(
                parsed,
                &scene,
                "high",
                4.0 / 3.0
            )
            .is_some(),
            expected
        );
        controller.handle_inputs(
            &mut nav,
            &scene,
            CanvasGizmoMode::Hidden,
            CanvasInteractionMode::Navigate,
            &[input(
                CanvasPointerPhase::Down,
                [0.0, 0.0],
                CanvasPointerButton::Left,
            )],
            4.0 / 3.0,
        );
        let boxed = controller.handle_inputs(
            &mut nav,
            &scene,
            CanvasGizmoMode::Hidden,
            CanvasInteractionMode::Navigate,
            &[input(
                CanvasPointerPhase::Up,
                [1.0, 1.0],
                CanvasPointerButton::Left,
            )],
            4.0 / 3.0,
        );
        assert_eq!(
            boxed.picked_object_ids.contains(&"high".to_owned()),
            expected
        );
    }
}
#[test]
fn view_navigation_persists_and_source_mask_change_cancels_once_on_empty_input() {
    let mut bank = ViewInteractions::default();
    let mut first = request("scene", 1);
    let game = request("game", 1);
    let mut object = CanvasSceneObject::new("selected", CanvasSceneShape::Cube);
    object.selected = true;
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let entry = bank.entry(&first).unwrap();
    let pointer = entry.navigation.view.project_world([0.0; 3]).unwrap();
    let begin = entry.interaction.handle_inputs(
        &mut entry.navigation,
        &scene,
        CanvasGizmoMode::Move,
        CanvasInteractionMode::Navigate,
        &[input(
            CanvasPointerPhase::Down,
            pointer,
            CanvasPointerButton::Left,
        )],
        4.0 / 3.0,
    );
    assert_eq!(begin.gizmo_interactions.len(), 1);
    bank.entry(&game).unwrap();
    assert!(bank
        .entries
        .get_mut("game")
        .unwrap()
        .interaction
        .cancel()
        .gizmo_interactions
        .is_empty());
    assert!(bank
        .entry(&first)
        .unwrap()
        .pending_cancel
        .gizmo_interactions
        .is_empty());
    first.view_camera.as_mut().unwrap().camera.cull_mask = CanvasLayerMask::NONE;
    let entry = bank.entry(&first).unwrap();
    let cancelled = std::mem::take(&mut entry.pending_cancel);
    assert_eq!(cancelled.gizmo_interactions.len(), 1);
    assert_eq!(
        cancelled.gizmo_interactions[0].phase,
        crate::canvas_scene::CanvasGizmoPhase::Cancel
    );
    assert!(bank
        .entry(&first)
        .unwrap()
        .pending_cancel
        .gizmo_interactions
        .is_empty());
    let entry = bank.entry(&first).unwrap();
    entry.navigation.handle_input(
        &input(
            CanvasPointerPhase::Down,
            [0.4, 0.5],
            CanvasPointerButton::Middle,
        ),
        4.0 / 3.0,
    );
    assert!(entry.navigation.handle_input(
        &input(
            CanvasPointerPhase::Move,
            [0.6, 0.5],
            CanvasPointerButton::Middle
        ),
        4.0 / 3.0
    ));
    entry.source.camera = entry.navigation.view.scene_camera();
    first.view_camera = Some(entry.source);
    let pose = entry.source.camera;
    assert_eq!(
        bank.entry(&first).unwrap().navigation.view.scene_camera(),
        pose
    );
}
#[test]
fn invalid_source_and_view_capacity_reject_without_replacing_existing_state() {
    let mut bank = ViewInteractions::default();
    let req = request("scene", 1);
    bank.entry(&req).unwrap();
    let mut invalid = req.clone();
    let eye = invalid.view_camera.unwrap().camera.position;
    invalid.view_camera.as_mut().unwrap().camera.target = Some(eye);
    assert!(bank.entry(&invalid).is_err());
    assert_eq!(bank.entries["scene"].source, req.view_camera.unwrap());
    for index in 1..16 {
        bank.entry(&request(&format!("view-{index}"), 1)).unwrap();
    }
    assert!(bank.entry(&request("overflow", 1)).is_err());
    assert_eq!(bank.entries.len(), 16);
}
