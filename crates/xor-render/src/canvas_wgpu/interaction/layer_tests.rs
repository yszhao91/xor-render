//! 掩码影响真实交互生产入口；不将这些CPU合同冒充GPU验收。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasSceneObject, CanvasSceneShape};
use xor_math::Vec3;

fn input(phase: CanvasPointerPhase, pointer: [f32; 2]) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: pointer[0],
        normalized_y: pointer[1],
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}
fn mask(scene: &mut CanvasSceneSnapshot, camera: OrbitCamera, value: u32) {
    let mut source = camera.scene_camera();
    source.cull_mask = CanvasLayerMask::from_bits(value);
    scene.camera = Some(source);
}

#[test]
fn all_pick_shapes_box_and_semantic_use_full_width_current_mask() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let pointer = camera.project(Vec3::ZERO, 1.0).unwrap();
    for kind in 0..4 {
        let mut object = CanvasSceneObject::new("pick", CanvasSceneShape::Cube);
        object.layers = CanvasLayerMask::from_bits(0x80000000);
        match kind {
            0 => {
                object.renderable = false;
                object.pick_path = vec![[0.0; 3]];
            }
            1 => {
                object.renderable = false;
                object.pick_path = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
            }
            2 => {
                object.renderable = false;
                object.pick_triangles =
                    vec![[[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]]].into();
            }
            _ => {}
        }
        let mut scene = CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        };
        let ray = camera.ray(pointer, 1.0);
        mask(&mut scene, camera, 0x80000001);
        assert!(pick_object(camera, &scene, &ray, pointer, 1.0).is_some());
        assert_eq!(
            pick_objects_in_rect(camera, &scene, [0.0, 0.0], [1.0, 1.0], 1.0).len(),
            1
        );
        assert!(semantic_target_position(camera, &scene, "pick", 1.0).is_some());
        mask(&mut scene, camera, 1);
        assert!(pick_object(camera, &scene, &ray, pointer, 1.0).is_none());
        assert!(pick_objects_in_rect(camera, &scene, [0.0, 0.0], [1.0, 1.0], 1.0).is_empty());
        assert!(semantic_target_position(camera, &scene, "pick", 1.0).is_none());
        scene.camera = None;
        assert!(
            pick_object(camera, &scene, &ray, pointer, 1.0).is_some(),
            "删除相机恢复ALL"
        );
    }
}

#[test]
fn hidden_selected_pressed_and_active_targets_cancel_once_on_empty_input() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(crate::canvas_scene::CanvasStandardView::Front);
    let pointer = camera.project(Vec3::ZERO, 1.0).unwrap();
    let mut object = CanvasSceneObject::new("active", CanvasSceneShape::Cube);
    object.selected = true;
    let mut hidden = object.clone();
    hidden.id = "hidden".into();
    hidden.layers = CanvasLayerMask::NONE;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![hidden, object],
        ..Default::default()
    };
    let mut controller = SceneInteractionController::default();
    let begin = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Move,
        CanvasInteractionMode::Navigate,
        &[input(CanvasPointerPhase::Down, pointer)],
        1.0,
    );
    assert_eq!(begin.gizmo_interactions[0].object_id, "active");
    mask(&mut scene, camera, 0);
    let cancelled = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Move,
        CanvasInteractionMode::Navigate,
        &[],
        1.0,
    );
    assert_eq!(cancelled.gizmo_interactions.len(), 1);
    assert_eq!(
        cancelled.gizmo_interactions[0].phase,
        CanvasGizmoPhase::Cancel
    );
    assert!(controller
        .handle_inputs(
            &mut camera,
            &scene,
            CanvasGizmoMode::Move,
            CanvasInteractionMode::Navigate,
            &[],
            1.0
        )
        .gizmo_interactions
        .is_empty());
    let released = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Move,
        CanvasInteractionMode::Navigate,
        &[
            input(CanvasPointerPhase::Up, pointer),
            input(CanvasPointerPhase::Click, pointer),
        ],
        1.0,
    );
    assert!(released.picked_object_id.is_none());
    let mode = CanvasInteractionMode::SelectOnWorkplane {
        origin: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
    };
    mask(&mut scene, camera, 1);
    let mut controller = SceneInteractionController::default();
    let moved = [pointer[0] + 0.1, pointer[1]];
    let dragging = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        mode,
        &[
            input(CanvasPointerPhase::Down, pointer),
            input(CanvasPointerPhase::Move, moved),
        ],
        1.0,
    );
    assert_eq!(
        dragging.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Begin
    );
    mask(&mut scene, camera, 0);
    let cancelled =
        controller.handle_inputs(&mut camera, &scene, CanvasGizmoMode::Hidden, mode, &[], 1.0);
    assert_eq!(
        cancelled.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Cancel
    );
    assert!(controller
        .handle_inputs(&mut camera, &scene, CanvasGizmoMode::Hidden, mode, &[], 1.0)
        .object_drag_interactions
        .is_empty());
    scene.objects[1].selected = false;
    mask(&mut scene, camera, 1);
    controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        mode,
        &[input(CanvasPointerPhase::Down, pointer)],
        1.0,
    );
    mask(&mut scene, camera, 0);
    let released = controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        mode,
        &[input(CanvasPointerPhase::Up, pointer)],
        1.0,
    );
    assert!(released.picked_object_id.is_none());
}
