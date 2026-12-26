//! 原质量与sanitized合同；CSM新值不借旧夹值。
use super::*;

#[test]
fn optional_program_budget_preserves_explicit_limits_without_clamping() {
    assert_eq!(
        ProductionRendererConfig::default().scene_optional_pipeline_limit,
        128
    );
    for limit in [0, 1, 31, 64, 128, u32::MAX] {
        let config = ProductionRendererConfig {
            scene_optional_pipeline_limit: limit,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(config.scene_optional_pipeline_limit, limit);
    }
}

#[test]
fn unsafe_external_values_are_sanitized() {
    let config = ProductionRendererConfig {
        shadow_depth_bias: -8,
        shadow_normal_bias: 1.0,
        exposure_ev: 99.0,
        bloom: BloomConfig {
            threshold: -3.0,
            knee: 0.0,
            intensity: 18.0,
            ..BloomConfig::default()
        },
        ..ProductionRendererConfig::default()
    }
    .sanitized();

    assert_eq!(config.shadow_depth_bias, 0);
    assert_eq!(config.shadow_normal_bias, 0.05);
    assert_eq!(config.exposure_ev, 12.0);
    assert_eq!(config.bloom.threshold, 0.0);
    assert_eq!(config.bloom.intensity, 4.0);
}

#[test]
fn local_lighting_defaults_and_explicit_quality_choices_survive_sanitization() {
    let defaults = ProductionRendererConfig::default();
    assert!(defaults.gpu_local_lights);
    assert!(!defaults.gpu_local_light_depth);
    assert!(!defaults.gpu_local_light_directory);
    assert_eq!(defaults.local_lighting_budget_bytes, 64 * 1024 * 1024);
    assert_eq!(
        defaults.target_budget_bytes,
        ProductionRendererConfig::AUTO_TARGET_BUDGET
    );
    assert_eq!(defaults.resident_texture_budget_bytes, 1024 * 1024 * 1024);
    assert_eq!(
        defaults.material_texture_residency,
        super::super::MaterialTextureResidencyPolicy::Full
    );
    assert!(defaults.gpu_environment_ibl);
    assert_eq!(defaults.environment_budget_bytes, 256 * 1024 * 1024);
    assert_eq!(defaults.environment_max_evaluations, 192 * 1024 * 1024);
    assert_eq!(
        defaults.environment_update_policy,
        super::super::EnvironmentUpdatePolicy::Immediate
    );
    assert!(defaults.default_directional_light_when_empty);
    let config = ProductionRendererConfig {
        gpu_local_lights: false,
        gpu_local_light_depth: true,
        gpu_local_light_directory: true,
        local_lighting_budget_bytes: 64,
        target_budget_bytes: 64,
        resident_texture_budget_bytes: 0,
        material_texture_residency: super::super::MaterialTextureResidencyPolicy::MaxDimension(0),
        gpu_environment_ibl: false,
        environment_budget_bytes: 0,
        environment_max_evaluations: 1,
        environment_update_policy: super::super::EnvironmentUpdatePolicy::Bounded,
        default_directional_light_when_empty: false,
        ..defaults
    }
    .sanitized();
    assert!(!config.gpu_local_lights);
    assert!(config.gpu_local_light_depth);
    assert!(config.gpu_local_light_directory);
    let dormant = ProductionRendererConfig {
        gpu_local_light_directory: true,
        ..defaults
    }
    .sanitized();
    assert!(dormant.gpu_local_light_directory && !dormant.gpu_local_light_depth);
    assert_eq!(config.local_lighting_budget_bytes, 64);
    assert_eq!(config.target_budget_bytes, 64);
    assert_eq!(config.resident_texture_budget_bytes, 0);
    assert_eq!(
        config.material_texture_residency,
        super::super::MaterialTextureResidencyPolicy::MaxDimension(0)
    );
    assert!(config.material_texture_residency.validate().is_err());
    assert!(!config.gpu_environment_ibl);
    assert_eq!(config.environment_budget_bytes, 0);
    assert_eq!(config.environment_max_evaluations, 1);
    assert_eq!(
        config.environment_update_policy,
        super::super::EnvironmentUpdatePolicy::Bounded
    );
    assert!(!config.default_directional_light_when_empty);
}
