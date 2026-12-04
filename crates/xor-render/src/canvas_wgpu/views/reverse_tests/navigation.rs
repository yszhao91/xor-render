//! Reverse-Z沿既有严格/legacy导航政策适配，不加入新夹值。
use super::*;

#[test]
fn reverse_orbit_strict_and_legacy_share_depth_math_without_changing_navigation_policy() {
    let mut source = source(false);
    source.projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 5.0,
        near: 0.0001,
        far: 100.0,
    };
    let author = ViewCamera::from_scene(source, [5, 200]).unwrap();
    let mut strict = OrbitCamera::default();
    strict.apply_validated_view_camera(author);
    assert_eq!(strict.scene_camera().projection, source.projection);
    let strict_view = ViewCamera::from_orbit(&strict, [5, 200]).unwrap();
    assert_eq!(strict_view.projection, author.projection);
    let mut legacy = OrbitCamera::default();
    legacy.apply_scene_camera(source);
    let CanvasProjection::Perspective {
        vertical_fov_degrees,
        near,
        far,
    } = legacy.scene_camera().projection
    else {
        panic!("legacy透视类型不变")
    };
    assert!((vertical_fov_degrees - 10.0).abs() < 1.0e-5);
    assert_eq!((near, far), (0.001, 100.0));
    let (_, p) = legacy.view_projection_parts(0.025);
    let (_, clamped) = legacy.view_projection_parts(0.1);
    assert_eq!(p, clamped);
    for camera in [
        strict_view,
        ViewCamera::from_orbit(&legacy, [5, 200]).unwrap(),
    ] {
        let (_, _, [near, far]) = camera.light_depth_camera();
        for (distance, expected) in [(near, 1.0), (far, 0.0)] {
            let clip = camera.projection * Vec4::new(0.0, 0.0, -distance, 1.0);
            assert!((clip.z / clip.w - expected).abs() < 8.0 * f32::EPSILON);
        }
    }
}
