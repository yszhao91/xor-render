//! 普通Navigate移动必须产生本事件ray/像素观察，而不是借前次Click的缓存。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasRequest},
    canvas_scene::{CanvasPixelQueryContext, CanvasSceneObject, CanvasSceneShape},
};
#[test]
fn navigate_move_has_fresh_hover_observation_and_idle_does_not_clear_it() {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        position: [0., 0., 5.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        rotation_degrees: [0.; 3],
        projection: crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 4.,
            near: 0.1,
            far: 20.,
        },
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
    });
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let request = RenderCanvasRequest {
        id: "hover-view".into(),
        rect: PhysicalCanvasRect::new(40, 20, 800, 600),
        profile: crate::canvas::RenderCanvasProfile::Cad,
        clear_color: [0., 0., 0., 1.],
        view_camera: None,
        auxiliary_outputs: Default::default(),
    };
    let pixels = CanvasPixelQueryContext::try_new(&request, [0.5, 0.5], 1.25, 6.).unwrap();
    let mut controller = SceneInteractionController::default();
    let mut moved = CanvasPointerInput {
        phase: CanvasPointerPhase::Move,
        button: None,
        normalized_x: 0.5,
        normalized_y: 0.5,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    };
    let output = controller.handle_inputs_with_geometry(
        &mut camera,
        &scene,
        (CanvasGizmoMode::Hidden, CanvasInteractionMode::Navigate),
        &[moved],
        PointerGeometry::Pixels(&pixels),
    );
    assert!(output.hover_requested && !output.selection_requested);
    assert_eq!(output.hovered_object_id.as_deref(), Some("part"));
    assert_eq!(output.pointer_pixel_context.as_ref(), Some(&pixels));
    assert!(output.selection_ray.is_some());
    let idle = controller.handle_inputs_with_geometry(
        &mut camera,
        &scene,
        (CanvasGizmoMode::Hidden, CanvasInteractionMode::Navigate),
        &[],
        PointerGeometry::Pixels(&pixels),
    );
    assert!(!idle.hover_requested && !idle.selection_requested);
    moved.normalized_x = 0.99;
    moved.normalized_y = 0.99;
    let blank = controller.handle_inputs_with_geometry(
        &mut camera,
        &scene,
        (CanvasGizmoMode::Hidden, CanvasInteractionMode::Navigate),
        &[moved],
        PointerGeometry::Pixels(&pixels),
    );
    assert!(blank.hover_requested && blank.hovered_object_id.is_none());
    assert_eq!(blank.pointer_pixel_context.unwrap().pointer(), [0.99, 0.99]);
    // 事务取消不拥有hover状态；无活动预览必须保持原Default回执。
    assert_eq!(controller.cancel(), CanvasInputOutcome::default());
    assert_eq!(controller.cancel(), CanvasInputOutcome::default());
    moved.phase = CanvasPointerPhase::Leave;
    let left = controller.handle_inputs_with_geometry(
        &mut camera,
        &scene,
        (CanvasGizmoMode::Hidden, CanvasInteractionMode::Navigate),
        &[moved],
        PointerGeometry::Pixels(&pixels),
    );
    assert!(left.hover_requested && left.hovered_object_id.is_none());
    assert!(!left.selection_requested && left.selection_ray.is_none());
}

#[test]
fn pointer_leave_clears_hover_without_selection_finish_or_workplane_cancel() {
    let mut camera = OrbitCamera::default();
    let scene = CanvasSceneSnapshot::default();
    let mut controller = SceneInteractionController::default();
    let down = CanvasPointerInput {
        phase: CanvasPointerPhase::Down,
        button: Some(CanvasPointerButton::Left),
        normalized_x: 0.5,
        normalized_y: 0.5,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    };
    controller.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::Navigate,
        &[down],
        1.,
    );
    assert!(controller.active_selection.is_some());
    let leave = CanvasPointerInput {
        phase: CanvasPointerPhase::Leave,
        button: None,
        ..down
    };
    for mode in [
        CanvasInteractionMode::Navigate,
        CanvasInteractionMode::Workplane {
            origin: [0.; 3],
            normal: [0., 0., 1.],
        },
    ] {
        let cleared = controller.handle_inputs(
            &mut camera,
            &scene,
            CanvasGizmoMode::Hidden,
            mode,
            &[leave],
            1.,
        );
        assert!(cleared.hover_requested && cleared.hovered_object_id.is_none());
        assert!(
            !cleared.selection_requested
                && !cleared.camera_changed
                && !cleared.workplane_finish_requested
        );
        assert!(cleared.workplane_clicks.is_empty() && cleared.workplane_hover.is_none());
        assert!(
            cleared.gizmo_interactions.is_empty() && cleared.object_drag_interactions.is_empty()
        );
        assert!(controller.active_selection.is_some(), "Leave不是Cancel/Up");
        assert!(cleared.selection_ray.is_none() && cleared.pointer_pixel_context.is_none());
    }
}
