use super::*;

#[test]
fn light_depth_matches_view_space_for_perspective_and_standard_orthographic_views() {
    for view in [
        None,
        Some(CanvasStandardView::Front),
        Some(CanvasStandardView::Top),
        Some(CanvasStandardView::Isometric),
    ] {
        let mut camera = OrbitCamera::default();
        if let Some(view) = view {
            camera.standard_view(view);
        }
        let (eye, forward, [near, far]) = camera.light_depth_camera();
        let eye = Vec3::new(eye[0], eye[1], eye[2]);
        let forward = Vec3::new(forward[0], forward[1], forward[2]);
        assert!((forward.length_squared() - 1.0).abs() < 1.0e-5);
        let matrix = Mat4::look_at_rh(eye, camera.target, camera.view_up);
        for depth in [near, 0.5 * (near + far), far] {
            let world = eye + forward * depth + matrix.x_axis.truncate() * 0.17;
            let actual = forward.dot(world - eye);
            let expected = -(matrix * Vec4::new(world.x, world.y, world.z, 1.0)).z;
            assert!((actual - expected).abs() < 2.0e-5 * depth.max(1.0));
        }
    }
}

#[test]
fn explicit_scene_target_projects_origin_to_view_center() {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [6.0, 4.5, 8.0],
        rotation_degrees: [-28.0, -42.0, 0.0],
        target: Some([0.0, 0.0, 0.0]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 45.0,
            near: 0.05,
            far: 5000.0,
        },
    });

    let projected = camera.project(Vec3::ZERO, 1.0).expect("原点应位于相机前方");
    assert!((projected[0] - 0.5).abs() < 1.0e-4);
    assert!((projected[1] - 0.5).abs() < 1.0e-4);
}

#[test]
fn right_drag_rotates_middle_drag_pans_and_wheel_zooms() {
    let mut camera = OrbitCamera::default();
    let original = camera;
    camera.handle_input(
        &input(
            CanvasPointerPhase::Down,
            Some(CanvasPointerButton::Right),
            0.5,
            0.5,
        ),
        16.0 / 9.0,
    );
    assert!(camera.handle_input(
        &input(
            CanvasPointerPhase::Move,
            Some(CanvasPointerButton::Right),
            0.7,
            0.4,
        ),
        16.0 / 9.0
    ));
    camera.handle_input(
        &input(
            CanvasPointerPhase::Click,
            Some(CanvasPointerButton::Right),
            0.7,
            0.4,
        ),
        16.0 / 9.0,
    );
    assert_ne!(camera.yaw, original.yaw);
    assert_ne!(camera.pitch, original.pitch);

    let distance = camera.distance;
    let mut wheel = input(CanvasPointerPhase::Wheel, None, 0.5, 0.5);
    wheel.delta_y = 1.0;
    assert!(camera.handle_input(&wheel, 16.0 / 9.0));
    assert!(camera.distance < distance);
}

#[test]
fn screen_center_ray_points_toward_target() {
    let camera = OrbitCamera::default();
    let ray = camera.ray([0.5, 0.5], 16.0 / 9.0);
    let expected = (camera.target - camera.eye()).normalize();
    assert!(ray.direction.dot(expected) > 0.999);
}

#[test]
fn coalesced_wheel_matches_multiple_steps_and_is_reversible() {
    for orthographic in [false, true] {
        let mut combined = OrbitCamera::default();
        if orthographic {
            combined.standard_view(CanvasStandardView::Front);
        }
        let original = combined;
        let mut steps = combined;
        let mut wheel = input(CanvasPointerPhase::Wheel, None, 0.5, 0.5);
        wheel.delta_y = 1.0;
        for _ in 0..8 {
            steps.handle_input(&wheel, 16.0 / 9.0);
        }
        wheel.delta_y = 8.0;
        combined.handle_input(&wheel, 16.0 / 9.0);
        assert!((combined.distance - steps.distance).abs() < 1.0e-4);
        if let Some(size) = combined.orthographic_size {
            assert!((size - steps.orthographic_size.unwrap()).abs() < 1.0e-4);
        }
        wheel.delta_y = -8.0;
        combined.handle_input(&wheel, 16.0 / 9.0);
        assert!((combined.distance - original.distance).abs() < 1.0e-4);
        if let Some(size) = combined.orthographic_size {
            assert!((size - original.orthographic_size.unwrap()).abs() < 1.0e-4);
        }
    }
}

#[test]
fn standard_view_preserves_target_and_switches_to_orthographic_projection() {
    let mut camera = OrbitCamera::default();
    let target = camera.target;

    assert!(camera.standard_view(CanvasStandardView::Top));
    assert_eq!(camera.target, target);
    assert_eq!(camera.locked_direction, Some(Vec3::Y));
    assert_eq!(camera.view_up, Vec3::new(0.0, 0.0, -1.0));
    assert!(camera.orthographic_size.is_some_and(|size| size > 0.0));

    let projected = camera
        .project(target, 16.0 / 9.0)
        .expect("标准视图目标点应保持可见");
    assert!((projected[0] - 0.5).abs() < 1.0e-4);
    assert!((projected[1] - 0.5).abs() < 1.0e-4);
}

fn input(
    phase: CanvasPointerPhase,
    button: Option<CanvasPointerButton>,
    normalized_x: f32,
    normalized_y: f32,
) -> CanvasPointerInput {
    CanvasPointerInput {
        phase,
        button,
        normalized_x,
        normalized_y,
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    }
}
