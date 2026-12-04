use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
#[test]
fn erosion_limits_count_retained_source_workspace_arc_conversion_and_true_work_before_execution() {
    let source = source(9, 7, vec![0.; 63]);
    let recipe = HeightfieldErosionRecipe::default();
    let plan = HeightfieldErosionPlan::new(&source, &recipe, Default::default()).unwrap();
    assert_eq!(plan.owned_peak_bytes, 63 * 20 + 4096);
    assert_eq!(plan.work_cell_visits, 63 * (3 * 16 + 16));
    let mut limits = HeightfieldErosionLimits::default();
    limits.heightfield.max_cpu_peak_bytes = plan.owned_peak_bytes - 1;
    assert!(HeightfieldErosionPlan::new(&source, &recipe, limits).is_err());
    limits.heightfield.max_cpu_peak_bytes = plan.owned_peak_bytes + 100;
    limits.heightfield.retained_source_bytes = 100;
    assert_eq!(
        HeightfieldErosionPlan::new(&source, &recipe, limits)
            .unwrap()
            .joint_peak_bytes,
        plan.owned_peak_bytes + 100
    );
    limits.heightfield.retained_source_bytes = 101;
    assert!(HeightfieldErosionPlan::new(&source, &recipe, limits).is_err());
    limits = Default::default();
    limits.max_work_cell_visits = plan.work_cell_visits - 1;
    assert!(HeightfieldErosionPlan::new(&source, &recipe, limits).is_err());
    let large = HeightfieldPayload::flat(2049, 2049, HeightfieldLimits::default()).unwrap();
    let hydraulic = HeightfieldErosionRecipe {
        thermal: None,
        hydraulic: Some(HeightfieldHydraulicErosion {
            iterations: 1,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(
        HeightfieldErosionPlan::new(&large, &hydraulic, Default::default()).is_err(),
        "2049²水力真实九组f64阵列超过256MiB"
    );
}
#[test]
fn erosion_cancel_mid_row_keeps_original_and_no_partial_payload_escapes() {
    let source = source(17, 9, (0..153).map(|i| (i % 17) as f32).collect());
    let original = source.source_digest();
    let recipe = HeightfieldErosionRecipe::default();
    let calls = AtomicUsize::new(0);
    let result = erode_heightfield(
        &source,
        &recipe,
        Default::default(),
        &|| calls.fetch_add(1, Ordering::Relaxed) > 24,
        |_| {},
    );
    assert!(result.unwrap_err().to_string().contains("取消"));
    assert_eq!(source.source_digest(), original);
}
#[test]
fn erosion_recipe_strict_units_and_version_do_not_extend_noise_v1_v2() {
    let recipe = HeightfieldErosionRecipe {
        version: 2,
        ..Default::default()
    };
    assert!(recipe.validate().is_err());
    let recipe = HeightfieldErosionRecipe {
        sample_spacing_m: [0., 1.],
        ..Default::default()
    };
    assert!(recipe.validate().is_err());
    let recipe = HeightfieldErosionRecipe {
        height_unit_m: f32::INFINITY,
        ..Default::default()
    };
    assert!(recipe.validate().is_err());
    let recipe = HeightfieldErosionRecipe {
        thermal: None,
        ..Default::default()
    };
    assert!(recipe.validate().is_err());
    let recipe = HeightfieldErosionRecipe {
        hydraulic: Some(HeightfieldHydraulicErosion {
            timestep_seconds: 0.5,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(recipe.validate().is_err());
    let mut json = serde_json::to_value(HeightfieldErosionRecipe::default()).unwrap();
    json["world_transform"] = serde_json::json!([1, 2, 3]);
    assert!(serde_json::from_value::<HeightfieldErosionRecipe>(json).is_err());
}
