//! 月球尺度的距离、构图和裁剪；这是CPU导航回归，不代表实际GPU画质/帧时验收。
use super::*;
use crate::canvas_scene::CanvasLayerMask;
use crate::canvas_wgpu::views::ViewCamera;

fn camera(strict: bool) -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    let source = CanvasSceneCamera {
        position: [0., 0., 8_000_000.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        cull_mask: CanvasLayerMask::ALL,
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.,
            near: 1.,
            far: 40_000_000.,
        },
    };
    if strict {
        camera.apply_validated_view_camera(ViewCamera::from_scene(source, [1200, 800]).unwrap());
    } else {
        camera.apply_scene_camera(source);
    }
    camera
}

fn wheel(delta_y: f32) -> CanvasPointerInput {
    CanvasPointerInput {
        phase: CanvasPointerPhase::Wheel,
        button: None,
        normalized_x: 0.5,
        normalized_y: 0.5,
        delta_x: 0.,
        delta_y,
        modifiers: Default::default(),
    }
}

#[test]
fn planetary_wheel_preserves_multi_million_metre_distance_and_inverse_motion() {
    for (strict, delta) in [(false, -1.), (false, 1.), (true, -1.), (true, 1.)] {
        let original = camera(strict);
        let mut camera = original;
        assert!(camera.handle_input(&wheel(delta), 1.5));
        let expected = original.distance * 0.88_f32.powf(delta);
        assert!((camera.distance - expected).abs() < 2.);
        assert!(camera.distance > 1_000_000.);
        assert!(camera.handle_input(&wheel(-delta), 1.5));
        assert!((camera.distance - original.distance).abs() < 2.);
    }
}

#[test]
fn planetary_dolly_does_not_snap_to_local_scene_distance_cap() {
    for strict in [false, true] {
        let mut camera = camera(strict);
        let start = camera.distance;
        let mut away = CanvasNavigationFrame::pointer(CanvasNavigationGesture::Dolly, [0., 100.]);
        away.normalized_delta = false;
        assert!(camera.navigate(away, [1200, 800]));
        assert!((camera.distance - start * 0.5_f32.exp()).abs() < 2.);
        assert!(camera.distance > start);
        away.delta[1] = -100.;
        assert!(camera.navigate(away, [1200, 800]));
        assert!((camera.distance - start).abs() < 2.);
    }
}

#[test]
fn lunar_radius_focus_keeps_complete_sphere_inside_projection_and_depth_range() {
    let radius = 1_737_400.;
    let mut ordinary = OrbitCamera::default();
    assert!(ordinary.focus(Vec3::ZERO, radius));
    assert!((ordinary.distance - radius * 4.2).abs() < 1.);
    assert!(ordinary.far > ordinary.distance + radius);
    for aspect in [0.5, 16. / 9.] {
        let mut camera = OrbitCamera::default();
        assert!(camera.focus_fitted(Vec3::ZERO, radius, aspect));
        assert!(camera.distance > 1_000_000.);
        assert!(camera.near < camera.distance - radius);
        assert!(camera.far > camera.distance + radius);
        for point in [
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            Vec3::NEG_X,
            Vec3::NEG_Y,
            Vec3::NEG_Z,
        ] {
            let projected = camera.project(point * radius, aspect).unwrap();
            assert!(
                projected
                    .into_iter()
                    .all(|value| (0.0..=1.0).contains(&value)),
                "{projected:?}"
            );
        }
    }
}
