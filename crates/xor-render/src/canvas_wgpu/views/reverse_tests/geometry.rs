//! 裁剪、重建、射线与CSM几何合同；使用父模块独立f64解析期望。
use super::*;

#[test]
fn reverse_actual_camera_crop_rays_reconstruction_and_csm_keep_positive_eye_depth() {
    for orthographic in [false, true] {
        let source = source(orthographic);
        let full = ViewCamera::from_scene(source, [80, 60]).unwrap();
        let request = RenderCanvasRequest {
            id: "reverse-crop".into(),
            rect: PhysicalCanvasRect::new(10, 20, 80, 60),
            profile: RenderCanvasProfile::Game,
            clear_color: [0.0; 4],
            auxiliary_outputs: Default::default(),
            view_camera: Some(RenderViewCamera {
                camera: source,
                cut_revision: 1,
                visibility_distance: Default::default(),
            }),
        };
        let plan =
            FrameViewsPlan::plan(&[request], [54, 47], &OrbitCamera::default(), u32::MAX).unwrap();
        let view = plan.views()[0];
        assert_eq!(view.rect, PhysicalCanvasRect::new(10, 20, 44, 27));
        assert_eq!(view.camera.projection_extent(), [80, 60]);
        assert_eq!(view.camera.light_depth_camera().2, [0.1, 100.0]);
        for normalized in [[0.0_f32, 0.0_f32], [0.7, 0.6], [1.0, 1.0]] {
            // 用实际裁剪尺寸独立映回原raster，不能把原projection_extent再次套入裁剪逆VP。
            let original = [
                f64::from(normalized[0]) * 44.0 / 80.0,
                f64::from(normalized[1]) * 27.0 / 60.0,
            ];
            let (ray, length) = view.camera.ray_segment(normalized);
            for (depth, endpoint, actual) in [
                (f64::from(0.1_f32), 1.0, ray.origin),
                (100.0, 0.0, ray.origin + ray.direction * length),
            ] {
                let expected = analytic_point(source, original, depth);
                assert_point(
                    [actual.x, actual.y, actual.z].map(f64::from),
                    expected,
                    depth,
                );
                assert_point(
                    homogeneous(view.camera.inverse_view_projection(), normalized, endpoint),
                    expected,
                    depth,
                );
                assert_point(
                    homogeneous(
                        full.inverse_view_projection(),
                        original.map(|v| v as f32),
                        endpoint,
                    ),
                    expected,
                    depth,
                );
            }
            let middle = analytic_point(source, original, 10.0);
            let clip = view.camera.view_projection()
                * Vec4::new(middle[0] as f32, middle[1] as f32, middle[2] as f32, 1.0);
            let expected_depth = if orthographic {
                (100.0 - 10.0) / (100.0 - f64::from(0.1_f32))
            } else {
                (f64::from(0.1_f32) / 10.0) * ((100.0 - 10.0) / (100.0 - f64::from(0.1_f32)))
            };
            assert!(
                (f64::from(clip.z / clip.w) - expected_depth).abs()
                    < 64.0 * f64::from(f32::EPSILON)
            );
        }
        let slice = view.camera.frustum_slice(10.0, 50.0).unwrap();
        for (corner, clipped) in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
            .into_iter()
            .enumerate()
        {
            let original = [clipped[0] * 44.0 / 80.0, clipped[1] * 27.0 / 60.0];
            for (plane, depth) in [10.0, 50.0].into_iter().enumerate() {
                let index = plane * 4 + corner;
                assert_point(
                    slice.world_corners[index],
                    analytic_point(source, original, depth),
                    depth,
                );
                assert!((slice.view_corners[index][2] + depth).abs() < 1.0e-10);
            }
        }
        assert!(view.camera.frustum_slice(0.0, 50.0).is_err());
        assert!(view.camera.frustum_slice(10.0, 101.0).is_err());
    }
}

#[test]
fn reverse_extreme_ratio_camera_keeps_finite_rays_and_csm_slices() {
    let mut source = source(false);
    source.position = [0.0; 3];
    source.target = Some([0.0, 0.0, -1.0]);
    source.projection = CanvasProjection::Perspective {
        vertical_fov_degrees: 50.0,
        near: 0.0001,
        far: 1.0e12,
    };
    let camera = ViewCamera::from_scene(source, [80, 60]).unwrap();
    for normalized in [[0.0_f32, 0.0_f32], [0.5, 0.5], [1.0, 1.0]] {
        let (ray, length) = camera.ray_segment(normalized);
        assert!(length.is_finite() && length > 0.0);
        let far = ray.origin + ray.direction * length;
        assert_point(
            [far.x, far.y, far.z].map(f64::from),
            analytic_point(source, normalized.map(f64::from), f64::from(1.0e12_f32)),
            f64::from(1.0e12_f32),
        );
    }
    let slice = camera.frustum_slice(1.0, 1.0e8).unwrap();
    for (corner, normalized) in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
        .into_iter()
        .enumerate()
    {
        for (plane, depth) in [1.0, 1.0e8].into_iter().enumerate() {
            let index = plane * 4 + corner;
            assert_point(
                slice.world_corners[index],
                analytic_point(source, normalized, depth),
                depth,
            );
            // 切片正眼深度由f64线性插值恢复，与Reverse深度大小关系无关。
            assert!((slice.view_corners[index][2] + depth).abs() <= 16.0 * f64::EPSILON * depth);
        }
    }
}
