use super::*;
use crate::HeightfieldLimits;

fn grid(width: u32, height: u32, values: &[f32]) -> HeightfieldPayload {
    HeightfieldPayload::from_heights(width, height, values.into(), HeightfieldLimits::default())
        .unwrap()
}

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1.0e-12,
        "{actual} != {expected}"
    );
}

#[test]
fn lunar_pad_earthwork_keeps_cut_and_fill_separate() {
    // 20 m × 10 m 的驻留舱场坪，现状跨 X 轴由 -2 m 匀坡升至 +2 m。
    // 取水平零高程为设计面；两侧各是一块 10 m × 10 m、平均厚 1 m 的楔体。
    let survey = grid(3, 3, &[-1., 0., 1., -1., 0., 1., -1., 0., 1.]);
    let design = grid(3, 3, &[0.; 9]);
    let quantities = survey
        .earthwork(&design, [20., 2., 10.], [0, 0, 2, 2])
        .unwrap();
    near(quantities.fill_m3, 100.);
    near(quantities.cut_m3, 100.);
    let west_pad = survey
        .earthwork(&design, [20., 2., 10.], [0, 0, 1, 2])
        .unwrap();
    near(west_pad.cut_m3, 0.);
    near(west_pad.fill_m3, 100.);
}

#[test]
fn crossing_within_one_triangle_preserves_the_fine_mesh_diagonal() {
    let survey = grid(3, 3, &[0.; 9]);
    let design = grid(3, 3, &[-1., 2., 0., 2., 0., 0., 0., 0., 0.]);
    let bounds = [0, 0, 1, 1];
    let q = survey.earthwork(&design, [2., 1., 2.], bounds).unwrap();
    // 单位正方形左下角的负三角，两直角边均为 1/3，平均深度 1/3。
    near(q.cut_m3, 1. / 54.);
    near(q.fill_m3, 32. / 27.);
    let reverse = design.earthwork(&survey, [2., 1., 2.], bounds).unwrap();
    near(reverse.cut_m3, q.fill_m3);
    near(reverse.fill_m3, q.cut_m3);
    assert_eq!(
        survey.earthwork(&survey, [2., 1., 2.], bounds).unwrap(),
        HeightfieldEarthwork::default()
    );
}

#[test]
fn earthwork_rejects_invalid_footprints_and_incompatible_grids() {
    let survey = grid(3, 3, &[0.; 9]);
    let different = grid(4, 3, &[0.; 12]);
    assert!(survey.earthwork(&different, [1.; 3], [0, 0, 1, 1]).is_err());
    for bounds in [[0, 0, 0, 1], [1, 0, 0, 1], [0, 0, 3, 1]] {
        assert!(survey.earthwork(&survey, [2., 1., 2.], bounds).is_err());
    }
    for scale in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(
            survey
                .earthwork(&survey, [1., scale, 1.], [0, 0, 1, 1])
                .is_err()
        );
    }
}
