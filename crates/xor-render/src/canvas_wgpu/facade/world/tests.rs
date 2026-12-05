//! 世界输入写回与旧交互域取消的纯CPU行为合同。
use super::*;
use crate::{
    canvas::{
        CanvasPointerButton, CanvasPointerPhase, PhysicalCanvasRect, RenderCanvasProfile,
        RenderViewCamera,
    },
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasObjectDragPhase, CanvasProjection,
        CanvasSceneCamera, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
        CanvasStandardView,
    },
    canvas_wgpu::{
        camera::OrbitCamera, interaction::SceneInteractionController,
        view_interaction::ViewInteractions,
    },
};
use rcmg_game::Vec3;

fn frame() -> CanvasWorldFrame {
    CanvasWorldFrame::new([100_000.0; 3], 0.001).unwrap()
}

fn world_request() -> RenderCanvasRequest<f64> {
    RenderCanvasRequest {
        id: "author".into(),
        rect: PhysicalCanvasRect::new(0, 0, 400, 300),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        auxiliary_outputs: Default::default(),
        view_camera: Some(RenderViewCamera {
            camera: CanvasSceneCamera {
                cull_mask: CanvasLayerMask::ALL,
                position: [100_000.123_456_789, 100_002.0, 100_005.0],
                target: Some([100_000.654_321_098, 100_000.0, 100_000.0]),
                rotation_degrees: [0.0; 3],
                up: Some([0.0, 1.0, 0.0]),
                projection: CanvasProjection::Perspective {
                    vertical_fov_degrees: 45.0,
                    near: 0.1,
                    far: 100.0,
                },
            },
            cut_revision: 7,
            visibility_distance: Default::default(),
        }),
    }
}

#[test]
fn world_input_without_camera_change_preserves_author_f64_request_bits() {
    let mut request = world_request();
    let original = request.clone();
    let local = frame()
        .localize_requests(std::slice::from_ref(&request))
        .unwrap();
    let local_camera = local[0].view_camera.unwrap();
    assert_ne!(
        frame()
            .world_position(local_camera.camera.position)
            .unwrap(),
        original.view_camera.unwrap().camera.position
    );
    write_back_camera(frame(), &mut request, Some(local_camera), false).unwrap();
    assert_eq!(request, original);
    write_back_camera(frame(), &mut request, None, true).unwrap();
    assert_eq!(request, original);
}

#[test]
fn world_input_navigation_writes_complete_same_frame_camera_without_changing_policy() {
    let mut request = world_request();
    let mut local = frame()
        .localize_requests(std::slice::from_ref(&request))
        .unwrap()[0]
        .view_camera
        .unwrap();
    local.camera.position[0] += 0.5;
    local.camera.target.as_mut().unwrap()[1] += 0.25;
    write_back_camera(frame(), &mut request, Some(local), true).unwrap();
    let actual = request.view_camera.unwrap();
    assert_eq!(
        actual.camera.position,
        frame().world_position(local.camera.position).unwrap()
    );
    assert_eq!(
        actual.camera.target.unwrap(),
        frame()
            .world_position(local.camera.target.unwrap())
            .unwrap()
    );
    assert_eq!(actual.cut_revision, local.cut_revision);
    assert_eq!(actual.visibility_distance, local.visibility_distance);
    assert_eq!(actual.camera.projection, local.camera.projection);
    assert_eq!(actual.camera.cull_mask, local.camera.cull_mask);
}

fn pointer(phase: CanvasPointerPhase, point: [f32; 2]) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: point[0],
        normalized_y: point[1],
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}

#[test]
fn world_coordinate_retirement_delivers_actual_drag_cancel_with_old_frame_once() {
    let mut camera = OrbitCamera::default();
    camera.standard_view(CanvasStandardView::Front);
    let center = camera.project(Vec3::ZERO, 1.0).unwrap();
    let mut object = CanvasSceneObject::new("dragged", CanvasSceneShape::Sphere);
    object.selected = true;
    object.pick_path = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mut interaction = SceneInteractionController::default();
    let preview = interaction.handle_inputs(
        &mut camera,
        &scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            pointer(CanvasPointerPhase::Down, center),
            pointer(CanvasPointerPhase::Move, [center[0] + 0.05, center[1]]),
        ],
        1.0,
    );
    assert_eq!(preview.object_drag_interactions.len(), 1);
    assert_eq!(
        preview.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Begin
    );
    let mut views = ViewInteractions::default();
    let cancelled = cancellations::capture(frame(), &mut interaction, &mut views);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0].world_frame, frame());
    assert_eq!(cancelled[0].view_id, None);
    let drag = &cancelled[0].outcome.object_drag_interactions[0];
    assert_eq!(drag.phase, CanvasObjectDragPhase::Cancel);
    assert_eq!(
        drag.start_world,
        preview.object_drag_interactions[0].start_world
    );
    assert_eq!(
        drag.current_world,
        preview.object_drag_interactions[0].current_world
    );
    assert_eq!(
        drag.delta_world,
        preview.object_drag_interactions[0].delta_world
    );
    assert!(cancellations::capture(frame(), &mut interaction, &mut views).is_empty());
}

#[test]
fn world_coordinate_retirement_clears_orbit_gesture_without_changing_camera() {
    let mut camera = OrbitCamera::default();
    let mut down = pointer(CanvasPointerPhase::Down, [0.5, 0.5]);
    down.button = Some(CanvasPointerButton::Right);
    camera.handle_input(&down, 1.0);
    let before = camera.scene_camera();
    camera.clear_pointer_gesture();
    let mut movement = pointer(CanvasPointerPhase::Move, [0.8, 0.6]);
    movement.button = None;
    assert!(!camera.handle_input(&movement, 1.0));
    assert_eq!(camera.scene_camera(), before);
}
