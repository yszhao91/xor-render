//! 与独立八角f64点投影对照原仿射区间Owner；不复刻空间树。
use super::*;
#[test]
fn query_affine_bounds_cover_f32_and_f64_corners_with_mirroring_skew_and_large_offset() {
    let boxes = [
        [[-1., -2., -3.], [1., 2., 3.]],
        [[1e6, 1e6, 1e6], [1e6 + 1., 1e6 + 2., 1e6 + 3.]],
    ];
    let matrices = [
        Mat4::IDENTITY,
        crate::canvas_scene::instance_transform([3., 4., 5.], [12., 25., 35.], [-2., 0.5, 3.]),
        Mat4::from_cols(
            rcmg_game::Vec4::new(1., 0., 0., 0.),
            rcmg_game::Vec4::new(0.5, 1., 0., 0.),
            rcmg_game::Vec4::new(0., 0.25, 1., 0.),
            rcmg_game::Vec4::new(-1e5, 2e5, 0., 1.),
        ),
    ];
    for local in boxes {
        for matrix in matrices {
            let actual = query_bounds(local, matrix, "oracle").unwrap();
            let cols =
                [matrix.x_axis, matrix.y_axis, matrix.z_axis, matrix.w_axis].map(|v| v.to_array());
            for bits in 0..8 {
                let p = std::array::from_fn::<_, 3, _>(|axis| local[(bits >> axis) & 1][axis]);
                let f32point = matrix * rcmg_game::Vec4::new(p[0], p[1], p[2], 1.);
                for axis in 0..3 {
                    let oracle = (0..3)
                        .map(|j| f64::from(cols[j][axis]) * f64::from(p[j]))
                        .sum::<f64>()
                        + f64::from(cols[3][axis]);
                    assert!(
                        f64::from(actual[0][axis]) <= oracle
                            && oracle <= f64::from(actual[1][axis])
                    );
                    assert!(
                        actual[0][axis] <= f32point.to_array()[axis]
                            && f32point.to_array()[axis] <= actual[1][axis]
                    );
                }
            }
        }
    }
}
#[test]
fn query_affine_bounds_reject_nonfinite_perspective_and_unordered_inputs() {
    for local in [
        [[1., 0., 0.], [0., 1., 1.]],
        [[f32::NAN, 0., 0.], [1., 1., 1.]],
    ] {
        assert!(query_bounds(local, Mat4::IDENTITY, "invalid").is_err());
    }
    let mut perspective = Mat4::IDENTITY;
    perspective.x_axis.w = 1.;
    assert!(query_bounds([[0.; 3], [1.; 3]], perspective, "invalid").is_err());
}
