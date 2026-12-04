//! 正交缩放能力及数值拒绝；不以CPU投影代替普通App现场验收。
use super::*;

fn wheel(delta: f32, anchor: (f32, f32)) -> CanvasPointerInput {
    CanvasPointerInput {
        phase: CanvasPointerPhase::Wheel,
        button: None,
        normalized_x: anchor.0,
        normalized_y: anchor.1,
        delta_x: 0.,
        delta_y: delta,
        modifiers: Default::default(),
    }
}
fn front() -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.standard_view(CanvasStandardView::Front);
    camera.target = Vec3::ZERO;
    camera
}
fn bits(camera: OrbitCamera) -> Vec<u32> {
    let mut values = vec![camera.target.x, camera.target.y, camera.target.z];
    values.extend([
        camera.distance,
        camera.near,
        camera.far,
        camera.fov_y_radians,
    ]);
    values.push(camera.orthographic_size.unwrap());
    values.into_iter().map(f32::to_bits).collect()
}

#[test]
fn orthographic_wheel_crosses_old_unit_floor_with_original_clip_bits() {
    let mut camera = front();
    let clips = [
        camera.near.to_bits(),
        camera.far.to_bits(),
        camera.distance.to_bits(),
        camera.fov_y_radians.to_bits(),
    ];
    assert!(camera.handle_input(&wheel(64., (0.5, 0.5)), 1.5));
    assert!(camera.handle_input(&wheel(32., (0.5, 0.5)), 1.5));
    assert!(camera.orthographic_size.unwrap() < 0.0001);
    assert_eq!(
        [
            camera.near.to_bits(),
            camera.far.to_bits(),
            camera.distance.to_bits(),
            camera.fov_y_radians.to_bits()
        ],
        clips
    );
    assert!(camera.valid_orthographic_scale(1.5));
}

#[test]
fn orthographic_coalesced_wheel_preserves_anchor_and_reverses() {
    let mut camera = front();
    let original = camera;
    let anchor = (0.37, 0.61);
    let before = camera.zoom_anchor(anchor, 1.5).unwrap();
    assert!(camera.handle_input(&wheel(8., anchor), 1.5));
    let projected = camera.project(before, 1.5).unwrap();
    assert!((projected[0] - anchor.0).abs() < 64. * f32::EPSILON);
    assert!((projected[1] - anchor.1).abs() < 64. * f32::EPSILON);
    assert!(camera.handle_input(&wheel(-8., anchor), 1.5));
    assert!(
        (camera.orthographic_size.unwrap() / original.orthographic_size.unwrap() - 1.).abs()
            < 64. * f32::EPSILON
    );
    assert!((camera.target - original.target).length() < 0.00001);
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length2 = d[0] * d[0] + d[1] * d[1];
    assert!(length2 > 0.);
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length2).clamp(0., 1.);
    ((p[0] - a[0] - t * d[0]).powi(2) + (p[1] - a[1] - t * d[1]).powi(2)).sqrt()
}

#[test]
fn micro_triangle_projection_scales_with_dpi_without_fabricating_pixels() {
    // 原Fraction反例的两个真交点和旧X，按最近偶数恢复f32；不是另一个示例。
    let words: [[u32; 2]; 3] = [[3046113277, 0], [880803796, 0], [3034578944, 3031433216]];
    let vertices = words.map(|p| Vec3::new(f32::from_bits(p[0]), f32::from_bits(p[1]), 0.));
    let target = (vertices[0] + vertices[1] + vertices[2]) / 3.;
    for scale in [1., 1.5, 2.] {
        // 同一800DIP逻辑视口的实际物理extent；不能把物理像素当DIP放宽间距。
        let physical = [1200. * scale, 800. * scale];
        let logical = [physical[0] / scale, physical[1] / scale];
        let aspect = physical[0] / physical[1];
        let mut camera = front();
        camera.target = target;
        assert!(camera.handle_input(&wheel(64., (0.5, 0.5)), aspect));
        assert!(camera.handle_input(&wheel(64., (0.5, 0.5)), aspect));
        let to_dip = |p: Vec3| {
            let ndc = camera.project(p, aspect).unwrap();
            [ndc[0] * logical[0], ndc[1] * logical[1]]
        };
        let p = to_dip(target);
        let boundary = vertices.map(to_dip);
        for i in 0..3 {
            assert!(segment_distance(p, boundary[i], boundary[(i + 1) % 3]) > 10.);
        }
    }
}

#[test]
fn invalid_and_unrepresentable_scale_rejection_is_atomic() {
    for factor in [
        0.,
        -1.,
        f32::NAN,
        f32::INFINITY,
        f32::MIN_POSITIVE,
        f32::MAX,
    ] {
        let mut camera = front();
        let original = bits(camera);
        assert!(!camera.zoom_orthographic(factor, (0.5, 0.5), 1.5));
        assert_eq!(bits(camera), original);
    }
    let mut camera = front();
    camera.target = Vec3::new(1.0e8, 1.0e8, 0.);
    camera.orthographic_size = Some(1000.);
    let original = bits(camera);
    assert!(!camera.zoom_orthographic(0.000001, (0.5, 0.5), 1.5));
    assert_eq!(bits(camera), original);
}

#[test]
fn orthographic_dolly_uses_same_scale_owner_and_keeps_perspective_legacy() {
    use crate::canvas_scene::{CanvasNavigationFrame, CanvasNavigationGesture};
    let mut camera = front();
    camera.orthographic_size = Some(0.05);
    assert!(camera.navigate(
        CanvasNavigationFrame::pointer(CanvasNavigationGesture::Dolly, [0., -0.1]),
        [1200, 800]
    ));
    assert!(camera.orthographic_size.unwrap() < 0.05);
    let mut perspective = OrbitCamera {
        distance: 0.05,
        ..OrbitCamera::default()
    };
    assert!(perspective.handle_input(&wheel(64., (0.5, 0.5)), 1.5));
    assert_eq!(perspective.distance, 0.05);
}
