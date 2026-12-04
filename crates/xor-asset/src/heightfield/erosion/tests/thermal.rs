use super::*;
#[test]
fn thermal_rectangular_single_donor_has_independent_exact_volume_golden() {
    let mut h = vec![0.; 9];
    h[4] = 10.;
    let source = source(3, 3, h);
    let recipe = HeightfieldErosionRecipe {
        sample_spacing_m: [2., 3.],
        thermal: Some(HeightfieldThermalErosion {
            iterations: 1,
            talus_angle_degrees: 0.,
            relaxation: 1.,
        }),
        ..Default::default()
    };
    let result = run(&source, &recipe);
    // 60m³供体只移动7.5m³；四角1.5m²、四边3m²独立得到不同高度。
    assert_eq!(
        result.payload.heights(),
        &[0.625, 0.3125, 0.625, 0.3125, 8.75, 0.3125, 0.625, 0.3125, 0.625]
    );
    assert_eq!(result.statistics.thermal_transferred_m3, 7.5);
    assert_eq!(volume(&source, [2., 3.], 1., 0.), 60.);
    assert_eq!(volume(&result.payload, [2., 3.], 1., 0.), 60.);
    assert_eq!(source.heights()[4], 10., "借入原源不能变化");
}
#[test]
fn thermal_below_talus_is_bitwise_stable_and_meter_scale_is_not_pixel_scale() {
    let source = source(
        7,
        5,
        (0..35).map(|i| (i % 7) as f32 * 0.125 - 0.5).collect(),
    );
    let recipe = HeightfieldErosionRecipe {
        sample_spacing_m: [2., 3.],
        ..Default::default()
    };
    let result = run(&source, &recipe);
    assert_eq!(result.payload.source_digest(), source.source_digest());
    assert_eq!(result.statistics.changed_samples, 0);
    let mut peak = vec![0.; 35];
    peak[17] = 12.;
    let source = super::source(7, 5, peak);
    let a = run(&source, &recipe);
    let scaled = HeightfieldErosionRecipe {
        sample_spacing_m: [4., 6.],
        height_unit_m: 2.,
        ..recipe
    };
    let b = run(&source, &scaled);
    assert_eq!(
        a.payload.source_digest(),
        b.payload.source_digest(),
        "横纵同米制比例扩张不能改变规范高度位型"
    );
    assert!(
        (b.statistics.thermal_transferred_m3 - 8. * a.statistics.thermal_transferred_m3).abs()
            <= 8. * f64::EPSILON * a.statistics.thermal_transferred_m3
    );
}
