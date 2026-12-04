//! 对真实相机Owner验证看向、公转、时间积分和像素世界比例，不复制相机算法。
use super::*;
use crate::canvas_scene::{CanvasNavigationFrame, CanvasNavigationGesture};
mod custom_up;
mod planetary;

fn movement(elapsed_seconds: f32, boost: bool) -> CanvasNavigationFrame {
    CanvasNavigationFrame {
        gesture: CanvasNavigationGesture::Fly,
        delta: [0.; 2],
        normalized_delta: false,
        movement: [1., 0., 1.],
        elapsed_seconds,
        speed_meters_per_second: 5.,
        boost,
    }
}

#[test]
fn scene_navigation_fly_preserves_eye_orbit_preserves_pivot_and_invalid_input_preserves_pose() {
    let mut camera = OrbitCamera::default();
    let eye = camera.eye();
    let pivot = camera.target;
    let mut input = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Fly, [80., 30.]);
    input.normalized_delta = false;
    assert!(camera.navigate(input, [1200, 800]));
    assert!((camera.eye() - eye).length() < 0.00001);
    assert!((camera.target - pivot).length() > 0.1);
    let pivot = camera.target;
    input.gesture = CanvasNavigationGesture::Orbit;
    assert!(camera.navigate(input, [1200, 800]));
    assert_eq!(camera.target, pivot);
    let pose = camera.scene_camera();
    input.delta[0] = f32::NAN;
    assert!(!camera.navigate(input, [1200, 800]));
    assert_eq!(camera.scene_camera(), pose);
}

#[test]
fn scene_navigation_flight_distance_is_time_based_diagonal_normalized_and_shift_accelerates() {
    let start = OrbitCamera::default();
    let integrate = |steps: u32, boost| {
        let mut camera = start;
        for _ in 0..steps {
            assert!(camera.navigate(movement(1. / steps as f32, boost), [1200, 800]));
        }
        camera.eye() - start.eye()
    };
    let a = integrate(30, false);
    let b = integrate(144, false);
    assert!((a - b).length() < 0.0002);
    assert!((a.length() - 5.).abs() < 0.0001);
    assert!((integrate(60, true).length() - 20.).abs() < 0.0002);
}

#[test]
fn scene_navigation_pan_uses_actual_fov_and_orthographic_pixels_and_focus_fits_narrow_view() {
    let mut camera = OrbitCamera::default();
    let start = camera.target;
    let delta = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Pan, [0., 100. / 800.]);
    let expected = 2. * camera.distance * (camera.fov_y_radians * 0.5).tan() * 100. / 800.;
    assert!(camera.navigate(delta, [1200, 800]));
    assert!(((camera.target - start).length() - expected).abs() < 0.00001);
    camera.standard_view(CanvasStandardView::Top);
    camera.orthographic_size = Some(40.);
    let start = camera.target;
    assert!(camera.navigate(delta, [1200, 800]));
    assert!(((camera.target - start).length() - 5.).abs() < 0.00001);
    let mut wide = OrbitCamera::default();
    let mut narrow = wide;
    wide.focus_fitted(Vec3::ZERO, 0.05, 2.);
    narrow.focus_fitted(Vec3::ZERO, 0.05, 0.5);
    assert!(narrow.distance > wide.distance);
    assert!(wide.distance < 1.);
    let horizontal_half = ((narrow.fov_y_radians * 0.5).tan() * 0.5).atan();
    assert!(narrow.distance * horizontal_half.sin() > 0.05);
}

#[test]
fn scene_navigation_dolly_uses_vertical_drag_only_and_reverse_motion_is_reversible() {
    let start = OrbitCamera::default();
    let mut horizontal = start;
    assert!(horizontal.navigate(
        CanvasNavigationFrame::pointer(CanvasNavigationGesture::Dolly, [0.2, 0.]),
        [1200, 800]
    ));
    assert!((horizontal.distance - start.distance).abs() < 0.00001);

    let mut dolly = start;
    let closer = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Dolly, [0., -0.1]);
    assert!(dolly.navigate(closer, [1200, 800]));
    assert!(dolly.distance < start.distance);
    let farther = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Dolly, [0., 0.1]);
    assert!(dolly.navigate(farther, [1200, 800]));
    assert!((dolly.distance - start.distance).abs() < 0.00001);
}
