use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape};
use rcmg_game::Vec3;

fn pointer(phase: CanvasPointerPhase, normalized_x: f32, normalized_y: f32) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x,
        normalized_y,
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}

fn scene_with_pickable_origin() -> CanvasSceneSnapshot {
    let mut object = CanvasSceneObject::new("sketch/demo/circle@edge", CanvasSceneShape::Sphere);
    object.position = [0.0, 0.0, 0.0];
    object.scale = [1.0, 1.0, 1.0];
    object.pick_path = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    object.visible = true;
    object.selectable = true;
    CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    }
}

#[test]
fn coalesced_down_and_up_emit_complete_object_drag_transaction() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let mut scene = scene_with_pickable_origin();
    scene.objects[0].selected = true;
    let center = camera.project(Vec3::ZERO, 1.0).expect("草图边中点应可见");
    let mut controller = SceneInteractionController::default();
    let outcome = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, center[0], center[1]),
            pointer(CanvasPointerPhase::Up, center[0] + 0.1, center[1] + 0.1),
        ],
        1.0,
    );

    assert_eq!(outcome.object_drag_interactions.len(), 2);
    assert_eq!(
        outcome.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Begin
    );
    assert_eq!(
        outcome.object_drag_interactions[1].phase,
        CanvasObjectDragPhase::Commit
    );
    assert!(outcome
        .object_drag_interactions
        .iter()
        .all(|interaction| interaction.object_id == "sketch/demo/circle@edge"));
}

#[test]
fn unselected_object_is_selected_before_it_can_be_dragged() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let scene = scene_with_pickable_origin();
    let center = camera.project(Vec3::ZERO, 1.0).expect("草图对象应可见");
    let mut controller = SceneInteractionController::default();
    let outcome = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, center[0], center[1]),
            pointer(CanvasPointerPhase::Up, center[0] + 0.1, center[1] + 0.1),
        ],
        1.0,
    );

    assert!(outcome.selection_requested);
    assert_eq!(
        outcome.picked_object_id.as_deref(),
        Some("sketch/demo/circle@edge")
    );
    assert!(outcome.object_drag_interactions.is_empty());
}

#[test]
fn blank_workplane_click_preserves_selection_point_for_domain_picking() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let mut controller = SceneInteractionController::default();
    let point = [0.68, 0.31];
    let outcome = controller.handle_inputs(
        &mut camera,
        &CanvasSceneSnapshot::default(),
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, point[0], point[1]),
            pointer(CanvasPointerPhase::Up, point[0], point[1]),
        ],
        1.73,
    );

    assert!(outcome.selection_requested);
    assert!(outcome.picked_object_id.is_none());
    assert!(outcome.selection_workplane_point.is_some());
    assert!(outcome
        .selection_workplane_tolerance
        .is_some_and(|value| value > 0.0));
}

#[test]
fn subpixel_object_motion_remains_a_click_instead_of_becoming_a_drag() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let scene = scene_with_pickable_origin();
    let center = camera.project(Vec3::ZERO, 1.0).expect("草图对象应可见");
    let mut controller = SceneInteractionController::default();
    let outcome = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, center[0], center[1]),
            pointer(
                CanvasPointerPhase::Up,
                center[0] + POINTER_DRAG_THRESHOLD * 0.25,
                center[1] + POINTER_DRAG_THRESHOLD * 0.25,
            ),
        ],
        1.0,
    );

    assert!(outcome.selection_requested);
    assert_eq!(
        outcome.picked_object_id.as_deref(),
        Some("sketch/demo/circle@edge")
    );
    assert!(outcome.object_drag_interactions.is_empty());
}

#[test]
fn zero_motion_gizmo_double_click_keeps_object_edit_activation() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let mut scene = scene_with_pickable_origin();
    scene.objects[0].selected = true;
    let center = camera.project(Vec3::ZERO, 1.0).expect("对象原点应可见");
    let mut controller = SceneInteractionController::default();
    let outcome = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Move,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0, 0.0, 0.0],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, center[0], center[1]),
            pointer(CanvasPointerPhase::DoubleClick, center[0], center[1]),
        ],
        1.0,
    );

    assert_eq!(outcome.gizmo_interactions.len(), 2);
    assert_eq!(outcome.gizmo_interactions[0].phase, CanvasGizmoPhase::Begin);
    assert_eq!(
        outcome.gizmo_interactions[1].phase,
        CanvasGizmoPhase::Commit
    );
    assert_eq!(outcome.gizmo_interactions[1].amount, 0.0);
    assert!(outcome.selection_requested);
    assert_eq!(
        outcome.double_clicked_object_id.as_deref(),
        Some("sketch/demo/circle@edge")
    );
}
