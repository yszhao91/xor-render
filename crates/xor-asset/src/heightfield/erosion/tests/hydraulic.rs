use super::*;
#[test]
fn hydraulic_flat_and_negative_zero_stay_defined_with_rain_and_evaporation_ledger() {
    let source = source(7, 5, vec![-0.; 35]);
    let recipe = HeightfieldErosionRecipe {
        sample_spacing_m: [2., 3.],
        hydraulic: Some(Default::default()),
        ..Default::default()
    };
    let result = run(&source, &recipe);
    assert_eq!(result.payload.source_digest(), source.source_digest());
    assert_eq!(result.statistics.changed_samples, 0);
    let r = recipe.hydraulic.unwrap();
    let area = 6. * 2. * 4. * 3.;
    let rain = area
        * f64::from(r.rainfall_m_per_second)
        * f64::from(r.timestep_seconds)
        * f64::from(r.iterations);
    let stats = &result.statistics;
    assert!((stats.rainfall_m3 - rain).abs() <= rain * 16. * f64::EPSILON);
    assert!(
        (stats.rainfall_m3 - stats.evaporated_m3 - stats.water_remaining_m3).abs()
            <= rain * 128. * f64::EPSILON
    );
    assert_eq!(stats.eroded_m3, 0.);
    assert_eq!(stats.soil_final_f64_m3, 0.);
}
#[test]
fn hydraulic_imported_rectangular_slope_erodes_transports_and_keeps_soil_and_water_balanced() {
    let mut samples = Vec::new();
    for z in 0..7 {
        for x in 0..9 {
            samples.push((8 - x) as f32 * 3. + ((z as f32 - 3.).abs() * 0.5));
        }
    }
    let source = source(9, 7, samples);
    let original = source.source_digest();
    let recipe = HeightfieldErosionRecipe {
        sample_spacing_m: [2., 3.],
        height_unit_m: 2.,
        thermal: None,
        hydraulic: Some(HeightfieldHydraulicErosion {
            iterations: 24,
            rainfall_m_per_second: 0.1,
            ..Default::default()
        }),
        ..Default::default()
    };
    let result = run(&source, &recipe);
    let stats = &result.statistics;
    assert!(
        stats.changed_samples > 0 && stats.eroded_m3 > 0. && stats.final_settled_m3 > 0.,
        "必须真正交换与运输泥沙"
    );
    let initial = volume(&source, recipe.sample_spacing_m, recipe.height_unit_m, 0.);
    let final_volume = volume(
        &result.payload,
        recipe.sample_spacing_m,
        recipe.height_unit_m,
        0.,
    );
    assert!((stats.soil_initial_m3 - initial).abs() <= initial * 8. * f64::EPSILON);
    assert!(stats.soil_balance_error_m3.abs() <= initial * 1e-12);
    assert!(
        (stats.eroded_m3 - stats.deposited_m3 - stats.final_settled_m3).abs() <= initial * 1e-12
    );
    assert!(
        (final_volume - initial).abs() <= stats.f32_quantization_bound_m3 + initial * 1e-12,
        "只允许明确逐样本f32舍入界"
    );
    assert!(stats.water_balance_error_m3.abs() <= stats.rainfall_m3 * 1e-12);
    assert_eq!(source.source_digest(), original);
    let repeated = run(&source, &recipe);
    assert_eq!(
        result.payload.source_digest(),
        repeated.payload.source_digest()
    );
}
