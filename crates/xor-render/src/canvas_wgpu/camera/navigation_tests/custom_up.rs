//! 独立轴交换期望验证自定义上方向，覆盖旧指针和严格View导航两条真实入口。
use super::*;
use crate::canvas_scene::CanvasLayerMask;
use crate::canvas_wgpu::views::ViewCamera;

fn camera(strict: bool) -> OrbitCamera {
    let source = CanvasSceneCamera {
        position: [0., 0., 10.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([2., 0., 0.]),
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 0.1,
            far: 100.,
        },
    };
    let mut result = OrbitCamera::default();
    if strict {
        result.apply_validated_view_camera(ViewCamera::from_scene(source, [1200, 800]).unwrap());
    } else {
        result.apply_scene_camera(source);
    }
    result
}

fn close(actual: Vec3, expected: [f32; 3]) {
    for (actual, expected) in [actual.x, actual.y, actual.z].into_iter().zip(expected) {
        assert!((actual - expected).abs() < 2e-5, "{actual} != {expected}");
    }
}

#[test]
fn custom_up_orbit_keeps_pivot_and_yaws_about_author_x_instead_of_global_y() {
    for strict in [false, true] {
        let mut camera = camera(strict);
        let up = camera.scene_camera().up;
        let mut input = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Orbit, [450., 0.]);
        input.normalized_delta = false;
        assert!(camera.navigate(input, [1200, 800]));
        close(camera.target, [0.; 3]);
        close(camera.eye(), [0., 10., 0.]);
        assert_eq!(camera.scene_camera().up, up);
        assert!((camera.distance - 10.).abs() < 1e-6);
    }
}

#[test]
fn custom_up_fly_preserves_eye_and_uses_author_up_right_and_forward_axes() {
    for strict in [false, true] {
        let mut look = camera(strict);
        let mut input = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Fly, [450., 0.]);
        input.normalized_delta = false;
        assert!(look.navigate(input, [1200, 800]));
        close(look.eye(), [0., 0., 10.]);
        close(look.target, [0., -10., 10.]);
        for (movement, expected) in [
            ([0., 1., 0.], [0.5, 0., 10.]),
            ([1., 0., 0.], [0., -0.5, 10.]),
            ([0., 0., 1.], [0., 0., 9.5]),
        ] {
            let mut flight = camera(strict);
            let frame = CanvasNavigationFrame {
                gesture: CanvasNavigationGesture::Fly,
                delta: [0.; 2],
                normalized_delta: false,
                movement,
                elapsed_seconds: 0.1,
                speed_meters_per_second: 5.,
                boost: false,
            };
            assert!(flight.navigate(frame, [1200, 800]));
            close(flight.eye(), expected);
        }
    }
}

#[test]
fn legacy_right_drag_uses_same_author_up_as_professional_orbit() {
    let mut camera = camera(false);
    let event = |phase, x| CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Right),
        normalized_x: x,
        normalized_y: 0.5,
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    };
    assert!(!camera.handle_input(&event(CanvasPointerPhase::Down, 0.5), 1.5));
    assert!(camera.handle_input(
        &event(
            CanvasPointerPhase::Move,
            0.5 + std::f32::consts::FRAC_PI_2 / 5.2
        ),
        1.5
    ));
    close(camera.eye(), [0., 10., 0.]);
    close(camera.target, [0.; 3]);
}

#[test]
fn repeated_pitch_near_custom_up_poles_keeps_finite_nonparallel_camera() {
    let mut camera = camera(true);
    let mut input = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Orbit, [30., 10000.]);
    input.normalized_delta = false;
    for _ in 0..20 {
        assert!(camera.navigate(input, [1200, 800]));
        let offset = (camera.eye() - camera.target).normalize_or_zero();
        assert!([offset.x, offset.y, offset.z]
            .into_iter()
            .all(f32::is_finite));
        assert!(offset.dot(Vec3::X).abs() < 0.9999);
        assert!(camera.project(Vec3::ZERO, 1.5).is_some());
    }
}
