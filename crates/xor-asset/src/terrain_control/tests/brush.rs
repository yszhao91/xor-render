use super::super::*;
use std::sync::Arc;
fn paint() -> TerrainControlBrushRecipe {
    TerrainControlBrushRecipe {
        version: 1,
        mode: TerrainControlBrushMode::Paint,
        points_uv: vec![[0.5, 0.5]],
        radius_m: 2.1,
        strength: 1.,
        weights: [1., 0., 0.],
        coverage: 1.,
    }
}
fn texel(source: &TerrainControlPayload, x: u32, z: u32) -> [u8; 4] {
    source.rgba()
        [((z * source.width() + x) * 4) as usize..((z * source.width() + x) * 4 + 4) as usize]
        .try_into()
        .unwrap()
}
#[test]
fn control_paint_erase_smooth_use_physical_span_and_leave_input_and_outside_unchanged() {
    let limits = TerrainControlLimits::default();
    let source = TerrainControlPayload::automatic(5, 3, limits).unwrap();
    let old = source.source_digest();
    let recipe = paint();
    let result = brush_control(&source, [8., 4.], &recipe, limits).unwrap();
    assert_eq!(source.source_digest(), old);
    assert!(source.rgba().iter().all(|v| *v == 0));
    assert_eq!(result.changed_samples, 5);
    assert_eq!(result.bounds, Some([1, 0, 3, 2]));
    assert_eq!(texel(&result.payload, 2, 1), [255, 0, 0, 255]);
    assert_eq!(texel(&result.payload, 0, 1), [0; 4]);
    assert_eq!(texel(&result.payload, 1, 0), [0; 4]);
    let mut mixed = recipe.clone();
    mixed.radius_m = 0.1;
    mixed.weights = [1., 1., 1.];
    mixed.coverage = 0.25;
    let mix = brush_control(&source, [8., 4.], &mixed, limits).unwrap();
    assert_eq!(
        texel(&mix.payload, 2, 1),
        [22, 21, 21, 64],
        "最大余数固定顺序，不能独立通道舍入"
    );
    assert_eq!(mix.changed_samples, 1);
    let mut erase = mixed.clone();
    erase.mode = TerrainControlBrushMode::Erase;
    let erased = brush_control(&mix.payload, [8., 4.], &erase, limits).unwrap();
    assert_eq!(erased.payload, source);
    let mut spike = source.rgba().to_vec();
    spike[28..32].copy_from_slice(&[255, 0, 0, 255]);
    let spike = TerrainControlPayload::from_rgba(5, 3, spike.into(), limits).unwrap();
    let mut smooth = mixed;
    smooth.mode = TerrainControlBrushMode::Smooth;
    let smoothed = brush_control(&spike, [8., 4.], &smooth, limits).unwrap();
    assert_eq!(texel(&smoothed.payload, 2, 1), [28, 0, 0, 28]);
    assert_eq!(smoothed.changed_samples, 1);
    for texel in result.payload.rgba().as_chunks::<4>().0 {
        assert_eq!(
            u16::from(texel[0]) + u16::from(texel[1]) + u16::from(texel[2]),
            u16::from(texel[3])
        );
    }
}
#[test]
fn control_stroke_limits_and_noop_arc_are_real_and_recipe_rejects_unknown_fields() {
    let source = TerrainControlPayload::automatic(5, 3, Default::default()).unwrap();
    let recipe = paint();
    let peak = source.logical_bytes() * 4 + 16;
    assert!(brush_control(
        &source,
        [8., 4.],
        &recipe,
        TerrainControlLimits {
            max_cpu_peak_bytes: peak - 1,
            ..Default::default()
        }
    )
    .is_err());
    assert!(brush_control(
        &source,
        [8., 4.],
        &recipe,
        TerrainControlLimits {
            max_cpu_peak_bytes: peak,
            ..Default::default()
        }
    )
    .is_ok());
    assert!(brush_control(
        &source,
        [8., 4.],
        &recipe,
        TerrainControlLimits {
            max_sample_visits: 14,
            ..Default::default()
        }
    )
    .is_err());
    assert!(brush_control(
        &source,
        [8., 4.],
        &recipe,
        TerrainControlLimits {
            max_sample_visits: 15,
            ..Default::default()
        }
    )
    .is_ok());
    let mut zero = recipe.clone();
    zero.strength = 0.;
    let unchanged = brush_control(&source, [8., 4.], &zero, Default::default()).unwrap();
    assert_eq!(unchanged.changed_samples, 0);
    assert_eq!(unchanged.bounds, None);
    assert!(Arc::ptr_eq(
        &source.rgba_arc(),
        &unchanged.payload.rgba_arc()
    ));
    for field in ["strength", "coverage", "radius_m"] {
        let mut bad = recipe.clone();
        match field {
            "strength" => bad.strength = f32::NAN,
            "coverage" => bad.coverage = 1.1,
            _ => bad.radius_m = 0.,
        };
        assert!(brush_control(&source, [8., 4.], &bad, Default::default()).is_err());
    }
    let mut bad = recipe.clone();
    bad.points_uv = vec![[0.5, 0.5]; 257];
    assert!(brush_control(&source, [8., 4.], &bad, Default::default()).is_err());
    bad.points_uv = vec![[f32::INFINITY, 0.5]];
    assert!(brush_control(&source, [8., 4.], &bad, Default::default()).is_err());
    bad = recipe.clone();
    bad.weights = [0.; 3];
    assert!(brush_control(&source, [8., 4.], &bad, Default::default()).is_err());
    assert!(brush_control(&source, [0., 4.], &recipe, Default::default()).is_err());
    let mut json = serde_json::to_value(&recipe).unwrap();
    json["world_position"] = serde_json::json!([0, 0, 0]);
    assert!(serde_json::from_value::<TerrainControlBrushRecipe>(json).is_err());
    assert_eq!(
        serde_json::from_value::<TerrainControlBrushRecipe>(serde_json::to_value(&recipe).unwrap())
            .unwrap(),
        recipe
    );
}

#[test]
fn smooth_snapshot_is_independent_of_scan_direction_and_normalization_keeps_zero_layers() {
    let limits = TerrainControlLimits::default();
    let mut raw = Vec::new();
    for i in 0..25_u32 {
        let a = ((i * 37) % 256) as u8;
        raw.extend_from_slice(&[a / 3, a / 3, a - 2 * (a / 3), a]);
    }
    let mirror = |bytes: &[u8]| {
        let mut result = Vec::new();
        for z in 0..5 {
            for x in (0..5).rev() {
                result.extend_from_slice(&bytes[(z * 5 + x) * 4..(z * 5 + x + 1) * 4]);
            }
        }
        result
    };
    let source = TerrainControlPayload::from_rgba(5, 5, raw.clone().into(), limits).unwrap();
    let reflected = TerrainControlPayload::from_rgba(5, 5, mirror(&raw).into(), limits).unwrap();
    let mut recipe = paint();
    recipe.mode = TerrainControlBrushMode::Smooth;
    recipe.radius_m = 3.1;
    let result = brush_control(&source, [4., 4.], &recipe, limits).unwrap();
    let reflected_result = brush_control(&reflected, [4., 4.], &recipe, limits).unwrap();
    assert_eq!(
        result.payload.rgba(),
        mirror(reflected_result.payload.rgba())
    );
    recipe.mode = TerrainControlBrushMode::Paint;
    recipe.weights = [0., 1., 0.];
    recipe.coverage = 0.5;
    let result = brush_control(&source, [4., 4.], &recipe, limits).unwrap();
    assert_eq!(
        texel(&result.payload, 2, 2),
        [0, 128, 0, 128],
        "强度1的零目标层不能被量化余数复活"
    );
}
