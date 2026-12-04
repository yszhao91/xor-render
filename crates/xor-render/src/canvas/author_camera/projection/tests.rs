//! 独立f64解析黄金值；仅证明CPU数学，不代表GPU性能或无限far准入。
use super::*;
use crate::canvas_scene::CanvasSceneCamera;

fn perspective(near: f32, far: f32) -> CanvasProjection {
    CanvasProjection::Perspective {
        vertical_fov_degrees: 60.0,
        near,
        far,
    }
}

fn projected_depth(matrix: Mat4, distance: f32) -> f32 {
    let clip = matrix * Vec4::new(0.0, 0.0, -distance, 1.0);
    clip.z / clip.w
}

fn point64(matrix: Mat4, input: [f64; 4]) -> [f64; 3] {
    let columns = [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis]
        .map(|column| column.to_array().map(f64::from));
    let value: [f64; 4] =
        std::array::from_fn(|row| (0..4).map(|col| columns[col][row] * input[col]).sum());
    std::array::from_fn(|axis| value[axis] / value[3])
}

#[test]
fn reverse_projection_matches_independent_f64_endpoints_and_extreme_ratio() {
    for (near, far) in [(0.1_f32, 100.0_f32), (0.0001, 1.0e12)] {
        for value in [
            perspective(near, far),
            CanvasProjection::Orthographic {
                vertical_size: 6.0,
                near,
                far,
            },
        ] {
            let matrix = projection(value, 2.0).unwrap();
            let (n, f) = (f64::from(near), f64::from(far));
            let mut previous = f64::INFINITY;
            for distance in [near, (n * f).sqrt() as f32, far * 0.5, far] {
                let s = f64::from(distance);
                // 由相似三角形/线性正交深度独立得到，未从生产矩阵倒推。
                let golden = if matches!(value, CanvasProjection::Perspective { .. }) {
                    (n / s) * ((f - s) / (f - n))
                } else {
                    (f - s) / (f - n)
                };
                let actual = f64::from(projected_depth(matrix, distance));
                let numerator_scale =
                    f64::from(matrix.z_axis.z).abs() * s + f64::from(matrix.w_axis.z).abs();
                let divisor = if matrix.z_axis.w == -1.0 { s } else { 1.0 };
                // 系数一次舍入、乘加及除法的保守浮点误差界；远端允许消减到0。
                let bound = 8.0 * f64::from(f32::EPSILON) * numerator_scale / divisor
                    + 2.0 * f64::from(f32::from_bits(1));
                assert!(
                    (actual - golden).abs() <= bound,
                    "{value:?} s={s}: {actual} vs {golden}, bound={bound}"
                );
                assert!(actual <= previous + bound);
                previous = actual;
            }
            assert!((projected_depth(matrix, near) - 1.0).abs() <= 8.0 * f32::EPSILON);
            assert!(projected_depth(matrix, far).abs() <= 8.0 * f32::EPSILON);
        }
    }
    let (near, far) = (0.0001_f32, 1.0e12_f32);
    let matrix = projection(perspective(near, far), 1.0).unwrap();
    assert!(matrix.z_axis.z > 0.0);
    assert!(projected_depth(matrix, far * 0.5) > 0.0);
    // 对照独立标准0..1的f32公式已舍入为1；不是用1-standard实现反向深度。
    let standard_a = far / (far - near);
    let standard_b = near * (far / (far - near));
    assert_eq!((standard_a * (far * 0.5) - standard_b) / (far * 0.5), 1.0);
}

#[test]
fn reverse_inverse_reconstructs_analytic_points_without_standard_depth_subtraction() {
    let (near, far) = (0.0001_f32, 1.0e12_f32);
    let matrix = projection(perspective(near, far), 2.0).unwrap();
    let inverse = matrix.inverse();
    assert!(finite_matrix(inverse));
    let tan = (60.0_f64.to_radians() * 0.5).tan();
    let (n, f) = (f64::from(near), f64::from(far));
    for distance in [n, 1.0, f * 0.5, f] {
        let depth = (n / distance) * ((f - distance) / (f - n));
        let ndc = [0.6, -0.4];
        let actual = point64(inverse, [ndc[0], ndc[1], depth, 1.0]);
        let golden = [
            ndc[0] * 2.0 * tan * distance,
            ndc[1] * tan * distance,
            -distance,
        ];
        // f32矩阵及其逆的一次构造误差按尺度计，不设不适用巨大far的绝对阈值。
        let bound = 32.0 * f64::from(f32::EPSILON) * distance;
        for (axis, (value, expected)) in actual.into_iter().zip(golden).enumerate() {
            assert!(
                (value - expected).abs() <= bound,
                "s={distance}, axis={axis}, {actual:?} vs {golden:?}"
            );
        }
    }
}

#[test]
fn reverse_coefficients_avoid_product_overflow_but_finite_ray_admission_stays_strict() {
    let value = perspective(1.0e20, 1.0e22);
    let matrix = projection(value, 1.0).unwrap();
    assert!(finite_matrix(matrix));
    assert!(matrix.w_axis.z > 0.0);
    let source = CanvasSceneCamera {
        position: [0.0; 3],
        rotation_degrees: [0.0; 3],
        target: None,
        up: None,
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        projection: value,
    };
    // 现有射线长度f32表示域仍有限；系数可构造不等于所有极大作者相机可发布。
    assert!(super::super::validate_author_camera(source).is_err());
    let near = 1.0e38_f32;
    let far = f32::from_bits(near.to_bits() + 1);
    assert!(projection(perspective(near, far), 1.0).is_err());
}

#[test]
fn reverse_author_projection_rejects_invalid_input_without_adding_clamps() {
    for (near, far) in [
        (0.0, 1.0),
        (-1.0, 2.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (0.1, f32::INFINITY),
    ] {
        assert!(projection(perspective(near, far), 1.0).is_err());
    }
    for aspect in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(projection(perspective(0.0001, 10.0), aspect).is_err());
    }
    for vertical_fov_degrees in [0.0, 180.0, f32::NAN] {
        assert!(projection(
            CanvasProjection::Perspective {
                vertical_fov_degrees,
                near: 0.0001,
                far: 10.0
            },
            1.0
        )
        .is_err());
    }
    for vertical_size in [0.0, -1.0, f32::INFINITY] {
        assert!(projection(
            CanvasProjection::Orthographic {
                vertical_size,
                near: 0.1,
                far: 10.0
            },
            1.0
        )
        .is_err());
    }
    let strict = projection(
        CanvasProjection::Perspective {
            vertical_fov_degrees: 5.0,
            near: 0.0001,
            far: 10.0,
        },
        0.025,
    )
    .unwrap();
    assert!((projected_depth(strict, 0.0001) - 1.0).abs() <= 8.0 * f32::EPSILON);
}
