//! 世界发布纯准入、严格继承投影及工作平面的实际相机/拾取合同。
use super::*;
use crate::{
    canvas::{CanvasPointerButton, CanvasPointerPhase},
    canvas_scene::{CanvasProjection, CanvasSceneCamera, CanvasSceneObject, CanvasSceneShape},
    canvas_wgpu::{camera::OrbitCamera, interaction::project_workplane},
};

fn world_frame() -> CanvasWorldFrame {
    CanvasWorldFrame::new([100_000.0; 3], 0.001).unwrap()
}

fn source(projection: CanvasProjection) -> CanvasWorldSceneSnapshot {
    CanvasWorldSceneSnapshot {
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
            position: [100_000.0, 100_000.0, 100_001.0],
            target: Some([100_000.0; 3]),
            rotation_degrees: [0.0; 3],
            up: Some([0.0, 1.0, 0.0]),
            projection,
        }),
        ..Default::default()
    }
}

fn strict_perspective() -> CanvasProjection {
    CanvasProjection::Perspective {
        vertical_fov_degrees: 5.0,
        near: 0.0001,
        far: 10.0,
    }
}

fn pointer(phase: CanvasPointerPhase, x: f32) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Right),
        normalized_x: x,
        normalized_y: 0.5,
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}

#[test]
fn world_scene_publication_inherits_actual_strict_projection_without_legacy_clamps() {
    for projection in [
        strict_perspective(),
        CanvasProjection::Orthographic {
            vertical_size: 0.005,
            near: 0.0001,
            far: 10.0,
        },
    ] {
        let source = source(projection);
        let prepared = prepare_world_scene(
            &source,
            world_frame(),
            CanvasWorldFrame::default(),
            &CanvasSceneSnapshot::default(),
            false,
        )
        .unwrap()
        .unwrap();
        assert!(prepared.rebased);
        let mut camera = OrbitCamera::default();
        camera.apply_validated_view_camera(prepared.camera.unwrap());
        assert_eq!(camera.scene_camera().projection, projection);
        // 包含窄长aspect，真实继承入口也不能使用legacy aspect>=0.1夹值。
        for extent in [[640, 480], [16, 256]] {
            let expected = ViewCamera::from_scene(prepared.scene.camera.unwrap(), extent).unwrap();
            let actual = ViewCamera::from_orbit(&camera, extent).unwrap();
            assert_eq!(actual.view_projection(), expected.view_projection());
            assert_eq!(actual.scene_camera().projection, projection);
        }
    }
}

#[test]
fn world_scene_publication_noop_and_same_author_object_update_preserve_navigation_gesture() {
    let source = source(strict_perspective());
    let current = world_frame().localize(&source).unwrap();
    let mut camera = OrbitCamera::default();
    camera.apply_validated_view_camera(
        ViewCamera::from_scene(current.camera.unwrap(), [1, 1]).unwrap(),
    );
    camera.handle_input(&pointer(CanvasPointerPhase::Down, 0.5), 1.0);
    assert!(camera.handle_input(&pointer(CanvasPointerPhase::Move, 0.6), 1.0));
    let navigated = camera.scene_camera();
    assert!(
        prepare_world_scene(&source, world_frame(), world_frame(), &current, true)
            .unwrap()
            .is_none()
    );
    let mut changed = source.clone();
    let object = CanvasSceneObject::new("added", CanvasSceneShape::Cube)
        .with_coordinates([100_000.0; 3], Vec::new());
    changed.objects.push(object);
    let prepared = prepare_world_scene(&changed, world_frame(), world_frame(), &current, true)
        .unwrap()
        .unwrap();
    assert!(prepared.camera.is_none());
    assert!(!prepared.rebased);
    assert_eq!(camera.scene_camera(), navigated);
    // 纯计划不要求相机重新适配，正在进行的同域手势继续生效。
    assert!(camera.handle_input(&pointer(CanvasPointerPhase::Move, 0.7), 1.0));
    assert_ne!(camera.scene_camera(), navigated);
    let mut new_author = source;
    new_author.camera.as_mut().unwrap().projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 6.0,
        near: 0.0001,
        far: 10.0,
    };
    assert!(
        prepare_world_scene(&new_author, world_frame(), world_frame(), &current, true)
            .unwrap()
            .unwrap()
            .camera
            .is_some()
    );
}

#[test]
fn world_scene_publication_rejects_tail_position_and_invalid_camera_before_commit() {
    let source = source(strict_perspective());
    let current = world_frame().localize(&source).unwrap();
    let original = current.clone();
    let current_frame = world_frame();
    let mut camera = OrbitCamera::default();
    camera.apply_validated_view_camera(
        ViewCamera::from_scene(current.camera.unwrap(), [1, 1]).unwrap(),
    );
    let original_camera = camera.scene_camera();
    let mut bad_tail = source.clone();
    let object = CanvasSceneObject::new("valid-before-tail", CanvasSceneShape::Cube)
        .with_coordinates(
            [100_000.0; 3],
            vec![[100_000.0; 3], [f64::NAN, 100_000.0, 100_000.0]],
        );
    bad_tail.objects.push(object);
    assert!(matches!(
        prepare_world_scene(&bad_tail, current_frame, current_frame, &current, true),
        Err(CanvasWorldError::NonFinitePosition)
    ));
    let mut bad_camera = source;
    bad_camera.camera.as_mut().unwrap().projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 180.0,
        near: 0.0001,
        far: 10.0,
    };
    assert!(matches!(
        prepare_world_scene(&bad_camera, current_frame, current_frame, &current, true),
        Err(CanvasWorldError::InvalidCamera(_))
    ));
    // 实际发布只消费成功的纯计划；拒绝没有候选可提交，也未借可变旧场景/相机。
    assert_eq!(current, original);
    assert_eq!(current_frame, world_frame());
    assert_eq!(camera.scene_camera(), original_camera);
}

#[test]
fn world_workplane_preflight_rejects_zero_and_preserves_plane_for_extreme_finite_normals() {
    let mut camera = OrbitCamera::default();
    camera.apply_validated_view_camera(
        ViewCamera::from_scene(
            world_frame()
                .localize(&source(strict_perspective()))
                .unwrap()
                .camera
                .unwrap(),
            [1, 1],
        )
        .unwrap(),
    );
    for normal in [[0.0; 3], [f32::INFINITY, 0.0, 1.0], [0.0, f32::NAN, 1.0]] {
        assert!(matches!(
            prepare_world_workplane(world_frame(), [100_000.0; 3], normal, false),
            Err(CanvasWorldError::InvalidWorkplane(_))
        ));
    }
    let expected = project_workplane(camera, [0.4, 0.6], 1.0, [0.0; 3], [0.0, 0.0, 1.0]).unwrap();
    for scale in [1.0, f32::MAX, f32::from_bits(1)] {
        for select in [false, true] {
            let mode =
                prepare_world_workplane(world_frame(), [100_000.0; 3], [0.0, 0.0, scale], select)
                    .unwrap();
            let (origin, normal) = match mode {
                CanvasInteractionMode::Workplane { origin, normal } if !select => (origin, normal),
                CanvasInteractionMode::SelectOnWorkplane { origin, normal } if select => {
                    (origin, normal)
                }
                _ => panic!("工作平面选择模式必须保留"),
            };
            assert_eq!(normal, [0.0, 0.0, 1.0]);
            assert_eq!(
                project_workplane(camera, [0.4, 0.6], 1.0, origin, normal).unwrap(),
                expected
            );
        }
    }
}
