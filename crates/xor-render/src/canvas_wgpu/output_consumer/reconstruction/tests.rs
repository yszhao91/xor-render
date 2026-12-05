//! 原相机范围、atlas裁剪、旧框架与错误输入的CPU数学合同。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect},
    canvas_world::CanvasWorldFrame,
};

pub(super) fn metadata() -> CanvasSurfaceOutputMetadata {
    CanvasSurfaceOutputMetadata {
        view_id: "partial".into(),
        rect: PhysicalCanvasRect::new(10, 20, 4, 2),
        target_extent: [14, 22],
        projection_extent: [4, 2],
        frame_index: 2,
        scene_revision: 3,
        identity_generation: 4,
        requested: CanvasAuxiliaryOutputs {
            motion_vectors: false,
            depth: true,
            normal_roughness: true,
            object_id: true,
        },
        source_sample_count: 4,
        motion_convention:
            crate::canvas_wgpu::CanvasMotionVectorConvention::CurrentMinusPreviousViewUv,
        depth_convention: CanvasDepthConvention::StandardZeroToOne,
        resolve: crate::canvas_wgpu::CanvasSurfaceResolve::NearestDepthSample,
        inverse_view_projection: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
        world_frame: CanvasWorldFrame::new([100_000.0, -100_000.0, 50_000.0], 0.001).unwrap(),
    }
}

#[test]
fn world_surface_reconstruction_preserves_encoded_world_frame() {
    let output = metadata();
    let world = output.reconstruct_world_position([11, 20], 0.25).unwrap();
    assert_eq!(world, [99_999.75, -99_999.5, 50_000.25]);
    assert_eq!(
        output.reconstruct_world_position([11, 20], 1.0).unwrap()[2],
        50_001.0
    );
    let mut later = output.clone();
    later.world_frame = CanvasWorldFrame::new([200_000.0; 3], 0.001).unwrap();
    assert_ne!(
        later.reconstruct_world_position([11, 20], 0.25).unwrap(),
        world
    );
    assert_eq!(
        output.reconstruct_world_position([11, 20], 0.25).unwrap(),
        world
    );
}

#[test]
fn world_surface_reconstruction_rejects_invalid_pixel_depth_and_projection() {
    let output = metadata();
    for pixel in [[9, 20], [14, 20], [10, 19], [10, 22]] {
        assert_eq!(
            output.reconstruct_world_position(pixel, 0.5),
            Err(CanvasSurfacePositionError::PixelOutsideView)
        );
    }
    for depth in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
        assert_eq!(
            output.reconstruct_world_position([11, 20], depth),
            Err(CanvasSurfacePositionError::InvalidDepth)
        );
    }
    let mut invalid = output.clone();
    invalid.inverse_view_projection[15] = 0.0;
    assert_eq!(
        invalid.reconstruct_world_position([11, 20], 0.5),
        Err(CanvasSurfacePositionError::InvalidProjection)
    );
    invalid.inverse_view_projection[0] = f32::NAN;
    assert_eq!(
        invalid.reconstruct_world_position([11, 20], 0.5),
        Err(CanvasSurfacePositionError::InvalidProjection)
    );
}

#[test]
fn world_surface_reconstruction_matches_original_pixels_after_real_right_bottom_crop() {
    use crate::{
        canvas::{RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera},
        canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
        canvas_wgpu::{
            camera::OrbitCamera,
            views::{FrameViewsPlan, ViewCamera},
        },
    };
    use rcmg_core::Mat4;
    use rcmg_game::{DVec4, Vec3};
    for projection in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 50.0,
            near: 0.1,
            far: 25.0,
        },
        CanvasProjection::Orthographic {
            vertical_size: 6.0,
            near: 0.1,
            far: 25.0,
        },
    ] {
        let camera = CanvasSceneCamera {
            cull_mask: CanvasLayerMask::ALL,
            position: [2.5, 1.75, 7.0],
            target: Some([0.0; 3]),
            rotation_degrees: [0.0; 3],
            up: Some([0.0, 1.0, 0.0]),
            projection,
        };
        let request = RenderCanvasRequest {
            id: "partial".into(),
            rect: PhysicalCanvasRect::new(10, 20, 80, 60),
            profile: RenderCanvasProfile::Game,
            clear_color: [0.0; 4],
            auxiliary_outputs: metadata().requested,
            view_camera: Some(RenderViewCamera {
                camera,
                cut_revision: 1,
                visibility_distance: Default::default(),
            }),
        };
        let planned =
            FrameViewsPlan::plan(&[request], [54, 47], &OrbitCamera::default(), u32::MAX).unwrap();
        let view = planned.views()[0];
        assert_eq!(view.rect, PhysicalCanvasRect::new(10, 20, 44, 27));
        let original = ViewCamera::from_scene(camera, [80, 60]).unwrap();
        let inverse = view.camera.inverse_view_projection();
        let columns = [
            inverse.x_axis.to_array(),
            inverse.y_axis.to_array(),
            inverse.z_axis.to_array(),
            inverse.w_axis.to_array(),
        ];
        let mut output = metadata();
        output.depth_convention = CanvasDepthConvention::ReverseZeroToOne;
        output.rect = view.rect;
        output.target_extent = [54, 47];
        output.projection_extent = view.camera.projection_extent();
        output.inverse_view_projection = std::array::from_fn(|index| columns[index / 4][index % 4]);
        assert_eq!(output.projection_extent, [80, 60]);
        let original_inverse = double_matrix(original.inverse_view_projection());
        let actual_inverse = double_matrix(inverse);
        // 从原/实际raster范围独立构造精确crop关系，不读取生产crop矩阵或重建结果。
        let (sx, sy) = (80.0 / 44.0, 60.0 / 27.0);
        let crop = Mat4::from_cols(
            DVec4::new(sx, 0.0, 0.0, 0.0),
            DVec4::new(0.0, sy, 0.0, 0.0),
            DVec4::new(0.0, 0.0, 1.0, 0.0),
            DVec4::new(sx - 1.0, 1.0 - sy, 0.0, 1.0),
        );
        for pixel in [[10, 20], [32, 30], [53, 46]] {
            let normalized = [
                f64::from(pixel[0] - 10) + 0.5,
                f64::from(pixel[1] - 20) + 0.5,
            ];
            let ray = original.ray([(normalized[0] / 80.0) as f32, (normalized[1] / 60.0) as f32]);
            for depth in [0.0, 0.3, 0.75, 1.0] {
                let clip = DVec4::new(
                    normalized[0] / 80.0 * 2.0 - 1.0,
                    1.0 - normalized[1] / 60.0 * 2.0,
                    f64::from(depth),
                    1.0,
                );
                let original_h = original_inverse * clip;
                let local = original_h.truncate() / original_h.w;
                let local_axes = [local.x, local.y, local.z];
                let ray_local = Vec3::new(local.x as f32, local.y as f32, local.z as f32);
                assert!((ray_local - ray.origin).cross(ray.direction).length() < 0.0001);
                let expected: [f64; 3] = std::array::from_fn(|axis| {
                    output.world_frame.origin()[axis] + local_axes[axis]
                });
                let bound = error_bound(
                    original_inverse,
                    actual_inverse,
                    crop,
                    clip,
                    output.world_frame,
                );
                let actual = output.reconstruct_world_position(pixel, depth).unwrap();
                for axis in 0..3 {
                    // 条件误差必须仍在既有世界预算内，不能用大容差掩盖错误crop/逆矩阵。
                    assert!(bound[axis] <= output.world_frame.maximum_local_error());
                    assert!(
                        (actual[axis] - expected[axis]).abs() <= bound[axis],
                        "{projection:?} pixel={pixel:?} depth={depth} axis={axis} actual={actual:?} expected={expected:?} bound={bound:?}"
                    );
                }
                // 反事实沿用original extent再次映NDC，重现历史双crop错误；须明确越界。
                let wrong_h = actual_inverse * clip;
                let wrong_local = wrong_h.truncate() / wrong_h.w;
                let wrong_local = [wrong_local.x, wrong_local.y, wrong_local.z];
                let wrong_error = (0..3)
                    .map(|i| (wrong_local[i] - local_axes[i]).abs())
                    .fold(0.0_f64, f64::max);
                assert!(wrong_error > 8.0 * bound.into_iter().fold(0.0_f64, f64::max));
            }
        }
    }
}

fn double_matrix(matrix: rcmg_core::Mat4) -> rcmg_core::Mat4<f64> {
    use rcmg_game::DVec4;
    let convert = |value: rcmg_game::Vec4| {
        DVec4::new(
            f64::from(value.x),
            f64::from(value.y),
            f64::from(value.z),
            f64::from(value.w),
        )
    };
    rcmg_core::Mat4::from_cols(
        convert(matrix.x_axis),
        convert(matrix.y_axis),
        convert(matrix.z_axis),
        convert(matrix.w_axis),
    )
}

/// 与actual像素结果无关的系数界：E=M_cropped*C_exact-M_original。
/// |delta_h_i|<=sum|E_ij*clip_j|；齐次相除界=(e_i+|p_i|e_w)/(|w|-e_w)。
/// 另计f64运算、最终f32量化和世界原点相加，far小w自然放大条件误差。
fn error_bound(
    original: rcmg_core::Mat4<f64>,
    actual: rcmg_core::Mat4<f64>,
    crop: rcmg_core::Mat4<f64>,
    clip: rcmg_game::DVec4,
    frame: CanvasWorldFrame,
) -> [f64; 3] {
    let composed = actual * crop;
    let values = |matrix: rcmg_core::Mat4<f64>| {
        [
            matrix.x_axis.to_array(),
            matrix.y_axis.to_array(),
            matrix.z_axis.to_array(),
            matrix.w_axis.to_array(),
        ]
    };
    let (delta, composed, original_values, actual_values) = (
        values(composed - original),
        values(composed),
        values(original),
        values(actual),
    );
    let clip_values = clip.to_array();
    let errors: [f64; 4] = std::array::from_fn(|row| {
        (0..4)
            .map(|col| {
                delta[col][row].abs() * clip_values[col].abs()
                    + 32.0
                        * f64::EPSILON
                        * (composed[col][row].abs()
                            + original_values[col][row].abs()
                            + actual_values[col][row].abs())
                        * (1.0 + clip_values[col].abs())
            })
            .sum()
    });
    let h = original * clip;
    let local = h.truncate() / h.w;
    let local = [local.x, local.y, local.z];
    let denominator = h.w.abs() - errors[3];
    assert!(denominator > 0.0, "测试矩阵必须具有有限的齐次误差界");
    std::array::from_fn(|axis| {
        let propagation = (errors[axis] + local[axis].abs() * errors[3]) / denominator;
        let rounded = (local[axis].abs() + propagation) as f32;
        let quantization = f64::from(rounded.next_up()) - f64::from(rounded);
        let world = (frame.origin()[axis] + local[axis]).abs();
        propagation + quantization + 2.0 * (world.next_up() - world)
    })
}
