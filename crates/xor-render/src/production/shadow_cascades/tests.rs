//! 覆盖原f64边界与休眠预设保真，不以配置类型冒称GPU级联。
use super::*;
use crate::production::{ProductionRendererConfig, ShadowQuality};
#[test]
fn csm_configuration_defaults_original_number_ranges_and_dormant_presets_are_strict() {
    let defaults = ProductionRendererConfig::default();
    assert_eq!(
        defaults.directional_shadow_mode,
        DirectionalShadowMode::Single
    );
    assert!(!defaults.uses_shadow_cascades());
    for mode in [
        DirectionalShadowMode::Single,
        DirectionalShadowMode::Cascades2,
        DirectionalShadowMode::Cascades4,
    ] {
        assert_eq!(mode.as_str().parse::<DirectionalShadowMode>(), Ok(mode));
    }
    assert!("Cascades3".parse::<DirectionalShadowMode>().is_err());
    let mut original = ShadowCascadeSettings::default().values().map(f64::from);
    original[1] = 1.000000001;
    assert_eq!(
        ShadowCascadeSettings::from_f64(original).unwrap_err().field,
        "split_lambda"
    );
    original = ShadowCascadeSettings::default().values().map(f64::from);
    original[0] = 1e-300;
    assert!(ShadowCascadeSettings::from_f64(original).is_err());
    for value in [f64::NAN, f64::INFINITY, -1.0, 8.000000001] {
        let mut values = ShadowCascadeSettings::default().values().map(f64::from);
        values[4] = value;
        assert!(ShadowCascadeSettings::from_f64(values).is_err());
    }
    let preset = ShadowCascadeSettings {
        max_distance: 71.0,
        split_lambda: 1.0,
        blend_fraction: 0.0,
        fade_fraction: 1.0,
        normal_bias_texels: 0.0,
        receiver_bias_texels: -0.0,
    };
    let config = ProductionRendererConfig {
        directional_shadow_mode: DirectionalShadowMode::Cascades4,
        shadow_quality: ShadowQuality::Disabled,
        shadow_cascades: preset,
        ..defaults
    }
    .sanitized();
    assert_eq!(
        config.shadow_cascades.values().map(f32::to_bits),
        preset.values().map(f32::to_bits)
    );
    assert!(!config.uses_shadow_cascades());
    assert_eq!(config.shadow_cascade_count(), 1);
    config.shadow_cascades.validate().unwrap();
}
