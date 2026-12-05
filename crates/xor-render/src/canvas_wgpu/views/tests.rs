//! 真相机与原子解析的CPU风险合同；不替代实际GPU或原生验收。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::camera::OrbitCamera,
};
use rcmg_core::Mat4;
use rcmg_game::Vec3;

fn source() -> CanvasSceneCamera {
    CanvasSceneCamera {
        position: [0.0, 0.0, 5.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        cull_mask: CanvasLayerMask::from_bits(1 << 31),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 10.0,
        },
    }
}
fn request(id: &str, x: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        id: id.into(),
        rect: PhysicalCanvasRect::new(x, 0, 100, 100),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        view_camera: Some(RenderViewCamera {
            visibility_distance: Default::default(),
            camera: source(),
            cut_revision: 7,
        }),
    }
}
fn columns(m: Mat4) -> [[f32; 4]; 4] {
    [
        m.x_axis.to_array(),
        m.y_axis.to_array(),
        m.z_axis.to_array(),
        m.w_axis.to_array(),
    ]
}

#[test]
fn strict_author_projection_and_navigation_export_do_not_clamp_or_round_trip_fov() {
    let mut source = source();
    source.position = [0.0, 0.0, 0.02];
    source.up = Some([0.0, 2.0, 0.0]);
    source.projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 7.123456,
        near: 0.0005,
        far: 10.0,
    };
    let parsed = ViewCamera::from_scene(source, [100, 100]).unwrap();
    assert_eq!(parsed.scene_camera(), source);
    let mut orbit = OrbitCamera::default();
    orbit.apply_validated_view_camera(parsed);
    assert_eq!(orbit.scene_camera().projection, source.projection);
    assert_eq!(orbit.scene_camera().up, source.up);
    assert!((orbit.eye().z - source.position[2]).abs() < 1.0e-6);
    let strict_narrow = ViewCamera::from_scene(source, [5, 200]).unwrap();
    let a = strict_narrow.ray([0.9, 0.5]);
    let b = orbit.ray([0.9, 0.5], 0.025);
    assert!((a.origin - b.origin).length() < 1.0e-5);
    assert!(a.direction.dot(b.direction) > 0.99999);
}

#[test]
fn invalid_projection_pose_up_and_inverse_fail_before_publishing_any_view() {
    let base = source();
    let mut cases = Vec::new();
    let mut value = base;
    value.position[0] = f32::NAN;
    cases.push(value);
    let mut value = base;
    value.target = Some(base.position);
    cases.push(value);
    let mut value = base;
    value.up = Some([0.0; 3]);
    cases.push(value);
    let mut value = base;
    value.up = Some([0.0, 0.0, 1.0]);
    cases.push(value);
    for (fov, near, far) in [
        (0.0, 0.1, 10.0),
        (180.0, 0.1, 10.0),
        (60.0, 0.0, 10.0),
        (60.0, 1.0, 1.0),
        (60.0, 0.1, f32::INFINITY),
    ] {
        let mut value = base;
        value.projection = CanvasProjection::Perspective {
            vertical_fov_degrees: fov,
            near,
            far,
        };
        cases.push(value);
    }
    for camera in cases {
        let first = request("first", 0);
        let mut last = request("last", 100);
        last.view_camera.as_mut().unwrap().camera = camera;
        let orbit = OrbitCamera::default();
        let before = columns(orbit.view_projection(1.0));
        let error = FrameViewsPlan::plan(&[first, last], [200, 100], &orbit, 1).unwrap_err();
        assert!(
            matches!(error,crate::canvas_wgpu::CanvasRenderError::InvalidCanvasView {view_id, ..} if view_id=="last")
        );
        assert_eq!(columns(orbit.view_projection(1.0)), before);
    }
}

#[test]
fn explicit_roll_and_orthographic_rays_keep_full_author_semantics() {
    let mut value = source();
    value.target = None;
    value.up = None;
    value.rotation_degrees = [0.0, 0.0, 90.0];
    value.projection = CanvasProjection::Orthographic {
        vertical_size: 3.0,
        near: 0.1,
        far: 10.0,
    };
    let camera = ViewCamera::from_scene(value, [200, 100]).unwrap();
    assert!(camera.up().dot(Vec3::new(-1.0, 0.0, 0.0)) > 0.999);
    let left = camera.ray([0.1, 0.5]);
    let right = camera.ray([0.9, 0.5]);
    assert!(left.direction.dot(right.direction) > 0.99999);
    assert!((left.origin - right.origin).length() > 1.0);
    assert!(camera.is_orthographic());
}

#[test]
fn clipped_view_preserves_original_pixels_projection_and_input_ray() {
    let original = request("clip", 50);
    let full = ViewCamera::from_scene(source(), [100, 100]).unwrap();
    let plan =
        FrameViewsPlan::plan(&[original], [125, 80], &OrbitCamera::default(), u32::MAX).unwrap();
    let view = plan.views()[0];
    assert_eq!(view.rect, PhysicalCanvasRect::new(50, 0, 75, 80));
    assert_eq!(view.camera.projection_extent(), [100, 100]);
    for point in [[0.0, 0.0, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.2, 0.0]] {
        let old = full.project_world(point).unwrap();
        let new = view.camera.project_world(point).unwrap();
        let mapped = view.original_to_clipped(old).unwrap();
        assert!((new[0] - mapped[0]).abs() < 1.0e-5 && (new[1] - mapped[1]).abs() < 1.0e-5);
        let restored = view.clipped_to_original(new);
        assert!((restored[0] - old[0]).abs() < 1.0e-5 && (restored[1] - old[1]).abs() < 1.0e-5);
        let a = full.ray(old);
        let b = view.camera.ray(mapped);
        assert!((a.origin - b.origin).length() < 1.0e-4);
        assert!(a.direction.dot(b.direction) > 0.99999);
    }
    assert!(view.original_to_clipped([0.9, 0.9]).is_none());
    assert!(view.original_to_clipped([f32::NAN, 0.5]).is_none());
}

#[test]
fn independent_identity_limit_and_overlap_are_atomic_but_touching_is_valid() {
    let orbit = OrbitCamera::default();
    let valid = FrameViewsPlan::plan(
        &[request("left", 0), request("right", 100)],
        [200, 100],
        &orbit,
        0,
    )
    .unwrap();
    assert_eq!(valid.views().len(), 2);
    assert_eq!(valid.views()[0].cull_mask, 1 << 31);
    for invalid in [
        vec![request("dup", 0), request("dup", 100)],
        vec![request("a", 0), request("b", 99)],
        vec![request("", 0)],
    ] {
        assert!(FrameViewsPlan::plan(&invalid, [200, 100], &orbit, 0).is_err());
    }
    let many: Vec<_> = (0..17)
        .map(|index| request(&format!("v{index}"), index * 100))
        .collect();
    assert!(FrameViewsPlan::plan(&many, [1700, 100], &orbit, 0).is_err());
    let mut clipped_away = request("away", 2000);
    clipped_away.view_camera.as_mut().unwrap().camera.position[0] = f32::NAN;
    let mut inherited = request("legacy", 0);
    inherited.view_camera = None;
    let plan = FrameViewsPlan::plan(&[inherited, clipped_away], [100, 100], &orbit, 0).unwrap();
    assert!(plan.is_independent() && plan.isolates_post());
    assert_eq!(plan.views()[0].cull_mask, 0);
}

#[test]
fn all_none_keeps_legacy_orbit_projection_truncation_and_authoritative_mask() {
    let orbit = OrbitCamera::default();
    let requests: Vec<_> = (0..17)
        .map(|_| {
            let mut r = request("legacy", 0);
            r.view_camera = None;
            r
        })
        .collect();
    let plan = FrameViewsPlan::plan(&requests, [75, 100], &orbit, 0x8000_0001).unwrap();
    assert_eq!(plan.views().len(), 16);
    assert!(!plan.is_independent());
    assert_eq!(
        columns(plan.views()[0].camera.view_projection()),
        columns(orbit.view_projection(0.75))
    );
    assert_eq!(plan.views()[0].cull_mask, 0x8000_0001);
    assert_eq!(
        plan.views()[0].camera.scene_camera().cull_mask,
        CanvasLayerMask::default_camera()
    );
}
