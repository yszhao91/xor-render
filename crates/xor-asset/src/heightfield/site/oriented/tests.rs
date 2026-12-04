use crate::{HeightfieldLimits, HeightfieldPayload};

fn grid(n: u32, heights: Vec<f32>) -> HeightfieldPayload {
    HeightfieldPayload::from_heights(n, n, heights.into(), HeightfieldLimits::default()).unwrap()
}

#[test]
fn oriented_site_grid_alignment_and_shared_boundaries() {
    let mut h = vec![0.; 25];
    // (3,2) 的高峰只影响 x>=2 的格元。候选止于 x=2 格点，二者只共边。
    h[2 * 5 + 3] = 12.;
    let survey = grid(5, h);
    let size = [8., 1., 4.];
    let expected = survey.site_profile(size, [0, 0, 2, 4]).unwrap();
    assert!(expected.accepts(0., 0.).unwrap());
    for angle in [0., 90., 180., 270., 360.] {
        assert_eq!(
            survey
                .oriented_site_profile(size, [-2., 0.], [4., 4.], angle)
                .unwrap(),
            expected
        );
    }
    assert_eq!(
        survey
            .oriented_site_profile(size, [0., 0.], [8., 4.], 0.)
            .unwrap(),
        survey.site_profile(size, [0, 0, 4, 4]).unwrap()
    );
}

#[test]
fn oriented_site_on_a_plane_has_extrema_at_rectangle_corners() {
    let mut heights = vec![];
    for z in -2..=2 {
        for x in -2..=2 {
            heights.push((2 * x + z) as f32);
        }
    }
    let survey = grid(5, heights);
    let p = survey
        .oriented_site_profile([4., 1., 4.], [0., 0.], [2.6, 0.15], 30.)
        .unwrap();
    // 线性高程 2x+z 投影在矩形两条单位轴上，再乘各自半长。
    let r = 3.0_f64.sqrt();
    let radius = (r + 0.5) * 1.3 + (1. - 0.5 * r) * 0.075;
    assert!((p.min_height_m + radius).abs() < 1e-12);
    assert!((p.max_height_m - radius).abs() < 1e-12);
    assert!((p.max_slope_degrees - 5.0_f64.sqrt().atan().to_degrees()).abs() < 1e-12);
}

#[test]
fn oriented_site_excludes_slopes_in_unused_corners_and_rejects_outside() {
    let mut h = vec![0.; 121];
    h[3 * 11 + 7] = 20.;
    let survey = grid(11, h);
    let size = [10., 1., 10.];
    assert!(
        !survey
            .site_profile(size, [2, 2, 8, 8])
            .unwrap()
            .accepts(1., 1.)
            .unwrap()
    );
    let site = survey
        .oriented_site_profile(size, [0., 0.], [8., 0.2], 45.)
        .unwrap();
    assert!(site.accepts(0., 0.).unwrap());
    for (center, extent, angle) in [
        ([4.5, 0.], [2., 1.], 45.),
        ([0., 0.], [2., 0.], 0.),
        ([0., 0.], [1., 1.], f64::NAN),
        ([4., 0.], [f64::from_bits(1), 1.], 0.),
    ] {
        assert!(
            survey
                .oriented_site_profile(size, center, extent, angle)
                .is_err()
        );
    }
}
