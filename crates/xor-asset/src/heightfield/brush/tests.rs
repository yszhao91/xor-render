use super::*;
use std::sync::Arc;

fn recipe(mode: HeightfieldBrushMode, strength: f32) -> HeightfieldBrushRecipe {
    HeightfieldBrushRecipe {
        version: 1,
        mode,
        points: vec![[0., 0.]],
        radius_m: 1.,
        strength,
    }
}

#[test]
fn rectangular_source_raises_and_lowers_in_meters_without_mutating_source_or_edge_bits() {
    let source =
        HeightfieldPayload::from_heights(5, 3, vec![-0.; 15].into(), Default::default()).unwrap();
    let original = source.heights_arc();
    let raised = recipe(HeightfieldBrushMode::Raise, 4.)
        .apply(&source, [4., 2., 2.], Default::default())
        .unwrap();
    assert_eq!(raised.changed_samples, 1);
    assert_eq!(raised.bounds, Some([2, 1, 2, 1]));
    assert_eq!(raised.payload.heights()[7], 2.);
    assert_eq!(source.heights()[7].to_bits(), (-0.0_f32).to_bits());
    assert_eq!(raised.payload.heights()[6].to_bits(), (-0.0_f32).to_bits());
    assert!(Arc::ptr_eq(&original, &source.heights_arc()));
    let lowered = recipe(HeightfieldBrushMode::Lower, 4.)
        .apply(&raised.payload, [4., 2., 2.], Default::default())
        .unwrap();
    assert_eq!(lowered.payload.heights()[7], 0.);
    let mut batch = recipe(HeightfieldBrushMode::Raise, 4.);
    batch.points.push([0., 0.]);
    assert_eq!(
        batch
            .apply(&source, [4., 2., 2.], Default::default())
            .unwrap()
            .payload
            .heights()[7],
        4.
    );
}

#[test]
fn smooth_reads_same_stamp_snapshot_including_true_rectangular_edge_neighborhood() {
    let source = HeightfieldPayload::from_heights(
        5,
        3,
        (0..15)
            .map(|i| if i == 0 { 9. } else { 0. })
            .collect::<Vec<_>>()
            .into(),
        Default::default(),
    )
    .unwrap();
    let mut brush = recipe(HeightfieldBrushMode::Smooth, 1.);
    brush.points = vec![[-2., -1.]];
    brush.radius_m = 4.;
    let result = brush
        .apply(&source, [4., 1., 2.], Default::default())
        .unwrap();
    assert_eq!(result.payload.heights()[0], 2.25);
    let t = 0.75_f64;
    let expected = (1.5 * t * t * (3. - 2. * t)) as f32;
    assert_eq!(result.payload.heights()[1].to_bits(), expected.to_bits());
    assert_eq!(source.heights()[0], 9.);
    let flat = HeightfieldPayload::flat(5, 3, Default::default()).unwrap();
    let same = brush
        .apply(&flat, [4., 1., 2.], Default::default())
        .unwrap();
    assert_eq!(same.changed_samples, 0);
    assert_eq!(same.bounds, None);
    assert!(Arc::ptr_eq(
        &flat.heights_arc(),
        &same.payload.heights_arc()
    ));
}

#[test]
fn invalid_brush_or_joint_capacity_rejects_before_source_mutation() {
    let source = HeightfieldPayload::flat(5, 3, Default::default()).unwrap();
    let base = recipe(HeightfieldBrushMode::Raise, 1.);
    for brush in [
        HeightfieldBrushRecipe {
            points: vec![],
            ..base.clone()
        },
        HeightfieldBrushRecipe {
            points: vec![[3., 0.]],
            ..base.clone()
        },
        HeightfieldBrushRecipe {
            radius_m: f32::NAN,
            ..base.clone()
        },
        recipe(HeightfieldBrushMode::Smooth, 2.),
    ] {
        assert!(brush
            .apply(&source, [4., 2., 2.], Default::default())
            .is_err());
    }
    let limits = HeightfieldLimits {
        max_cpu_peak_bytes: source.logical_bytes() * 3,
        ..Default::default()
    };
    assert!(base.apply(&source, [4., 2., 2.], limits).is_err());
    assert!(base
        .apply(&source, [4., f32::MIN_POSITIVE, 2.], Default::default())
        .is_ok());
    let mut huge = base;
    huge.strength = f32::MAX;
    assert!(huge
        .apply(&source, [4., f32::MIN_POSITIVE, 2.], Default::default())
        .is_err());
    assert!(source.heights().iter().all(|v| *v == 0.));
}
