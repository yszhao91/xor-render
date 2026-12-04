use crate::{HeightfieldLimits, HeightfieldPayload};

fn grid(width: u32, height: u32, values: Vec<f32>) -> HeightfieldPayload {
    HeightfieldPayload::from_heights(width, height, values.into(), HeightfieldLimits::default())
        .unwrap()
}

#[test]
fn site_profile_finds_an_interior_peak_and_uses_physical_spacing() {
    // 场坪中心与四角均为 -2 m，偏离这些点的一处格点突起至 4 m。
    let mut values = vec![-1.; 49];
    values[2 * 7 + 2] = 2.;
    let source = grid(7, 7, values);
    let site = source.site_profile([12., 2., 18.], [0, 0, 6, 6]).unwrap();
    assert_eq!(
        (site.min_height_m, site.max_height_m, site.relief_m()),
        (-2., 4., 6.)
    );
    assert_eq!(site.steepest_cell, [1, 1]);
    // 第一处最陡三角的两条水平投影边为 2 m 和 3 m，高差均为 6 m。
    // 独立对照取三维边叉积的法向 (-18, 6, -12)，用法向对竖直轴的夹角求坡度。
    let expected = (6.0_f64 / (18.0_f64.powi(2) + 6.0_f64.powi(2) + 12.0_f64.powi(2)).sqrt())
        .acos()
        .to_degrees();
    assert!((site.max_slope_degrees - expected).abs() < 1e-12);
    assert!(site.accepts(site.max_slope_degrees, 6.).unwrap());
    assert!(!site.accepts(70., 6.).unwrap());
    assert!(!site.accepts(90., 5.99).unwrap());
    let flat = source.site_profile([12., 2., 18.], [3, 3, 6, 6]).unwrap();
    assert!(flat.accepts(0., 0.).unwrap());
    assert_eq!(flat.steepest_cell, [3, 3]);
}

#[test]
fn site_profile_matches_the_first_triangle_of_a_single_cell() {
    // 只升高第一片三角的独占角；第二片水平。
    let source = grid(3, 3, vec![2., 0., 0., 0., 0., 0., 0., 0., 0.]);
    let size = [4., 1., 8.];
    let site = source.site_profile(size, [0, 0, 1, 1]).unwrap();
    let sample = source.surface_sample(size, [-1.5, -3.0]).unwrap().unwrap();
    let angle = f64::from(sample.geometric_normal[1]).acos().to_degrees();
    assert!((site.max_slope_degrees - angle).abs() < 1e-5);
    assert_eq!(
        source
            .surface_sample(size, [-0.25, -0.5])
            .unwrap()
            .unwrap()
            .geometric_normal[1],
        1.
    );
    // 地形大小和矩形必须有效；无采样覆盖时应报错。
    assert!(source.site_profile(size, [1, 1, 1, 2]).is_err());
    assert!(source.site_profile(size, [0, 0, 3, 2]).is_err());
    assert!(source.site_profile([0., 1., 1.], [0, 0, 2, 2]).is_err());
    assert!(site.accepts(f64::NAN, 0.).is_err());
    assert!(site.accepts(91., 2.).is_err());
    assert!(site.accepts(45., -1.).is_err());
    assert!(site.accepts(45., f64::INFINITY).is_err());
}
