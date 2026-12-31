use super::*;
use crate::canvas_scene::{CanvasGizmoBasis, CanvasProjection, CanvasSceneCamera};
use crate::canvas_wgpu::camera::OrbitCamera;

#[test]
fn rotated_centimetre_author_axis_picks_and_drags_in_same_display_basis() {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(CanvasSceneCamera {
        position: [0., 0., 10.],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        projection: CanvasProjection::Orthographic {
            vertical_size: 8.,
            near: 0.01,
            far: 100.,
        },
        rotation_degrees: [0.; 3],
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
    });
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let mut object = CanvasSceneObject::new("author", CanvasSceneShape::Cube);
    object.gizmo_basis = CanvasGizmoBasis {
        rotation_xyzw: [0., 0., h, h],
        units_per_author_unit: 0.01,
    };
    let start = camera.project(Vec3::new(0., 0.8, 0.), 1.).unwrap();
    assert_eq!(
        pick_gizmo(camera, &object, start, 1.),
        Some(CanvasGizmoAxis::X)
    );
    let current = camera.project(Vec3::new(0., 1.6, 0.), 1.).unwrap();
    let mut active = ActiveGizmo {
        object_id: object.id.clone(),
        mode: CanvasGizmoMode::Move,
        axis: CanvasGizmoAxis::X,
        basis: object.gizmo_basis,
        start,
        coupling: Default::default(),
        space: None,
        scalar: None,
        last_amount: 0.,
    };
    let moved = drag_amount(camera, &object, &active, current, 1.).unwrap();
    assert!(
        (moved - 80.).abs() < 1e-4,
        "0.8 米应移动 80 厘米，实际 {moved}"
    );
    active.mode = CanvasGizmoMode::Rotate;
    assert!((drag_amount(camera, &object, &active, current, 1.).unwrap() - 45.).abs() < 1e-4);
    active.mode = CanvasGizmoMode::Scale;
    assert!((drag_amount(camera, &object, &active, current, 1.).unwrap() - 0.5).abs() < 1e-6);
}

#[test]
fn changing_author_basis_cancels_the_original_gizmo_once() {
    use crate::canvas_scene::{CanvasGizmoPhase, CanvasInputOutcome};
    use crate::canvas_wgpu::interaction::SceneInteractionController;
    let mut object = CanvasSceneObject::new("author", CanvasSceneShape::Cube);
    let mut controller = SceneInteractionController {
        active_gizmo: Some(ActiveGizmo {
            object_id: object.id.clone(),
            mode: CanvasGizmoMode::Move,
            axis: CanvasGizmoAxis::X,
            basis: object.gizmo_basis,
            start: [0.; 2],
            coupling: Default::default(),
            space: None,
            scalar: None,
            last_amount: 12.,
        }),
        ..Default::default()
    };
    object.gizmo_basis.units_per_author_unit = 0.01;
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mut result = CanvasInputOutcome::default();
    controller.validate_active(&scene, None, &mut result);
    assert_eq!(result.gizmo_interactions.len(), 1);
    assert_eq!(result.gizmo_interactions[0].phase, CanvasGizmoPhase::Cancel);
    assert_eq!(result.gizmo_interactions[0].amount, 12.);
    controller.validate_active(&scene, None, &mut result);
    assert_eq!(result.gizmo_interactions.len(), 1);
}
