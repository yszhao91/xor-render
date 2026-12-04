//! 原f64域端点与休眠预设保真；不依赖Shader生成期望值。
use super::*;
use crate::production::{ProductionRendererConfig, RuntimeRenderOptions};

#[test]
fn specular_aa_preserves_disabled_presets_and_strict_original_numeric_domain() {
    let defaults = ProductionRendererConfig::default();
    assert_eq!(defaults.specular_aa, SpecularAaMode::Disabled);
    assert_eq!(defaults.specular_aa_settings.values(), [0.15, 0.2]);
    for values in [[0.0, 0.0], [0.25, 1.0], [-0.0, -0.0], [0.125, 0.4]] {
        let settings = SpecularAaSettings::from_f64(values).unwrap();
        let bits = values.map(|value| (value as f32).to_bits());
        for mode in [
            SpecularAaMode::Disabled,
            SpecularAaMode::Geometric,
            SpecularAaMode::GeometricAndTexture,
        ] {
            let config = ProductionRendererConfig {
                specular_aa: mode,
                specular_aa_settings: settings,
                ..defaults
            };
            assert_eq!(
                config
                    .sanitized()
                    .specular_aa_settings
                    .values()
                    .map(f32::to_bits),
                bits
            );
            let accepted = RuntimeRenderOptions::new(config).unwrap().renderer_config();
            assert_eq!(accepted.specular_aa, mode);
            assert_eq!(
                accepted.specular_aa_settings.values().map(f32::to_bits),
                bits
            );
        }
    }
    for index in 0..2 {
        let maximum = [0.25, 1.0][index];
        for bad in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            -f64::from_bits(1),
            maximum + f64::EPSILON,
            f64::MAX,
        ] {
            let mut original = [0.15, 0.2];
            original[index] = bad;
            assert!(
                SpecularAaSettings::from_f64(original).is_err(),
                "原f64不能舍入绕过端点：{index}/{bad}"
            );
        }
        for bad in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -f32::from_bits(1),
            f32::MAX,
        ] {
            let mut values = [0.15, 0.2];
            values[index] = bad;
            let settings = SpecularAaSettings {
                screen_space_variance: values[0],
                threshold: values[1],
            };
            let config = ProductionRendererConfig {
                specular_aa_settings: settings,
                ..defaults
            };
            assert_eq!(
                config
                    .sanitized()
                    .specular_aa_settings
                    .values()
                    .map(f32::to_bits),
                values.map(f32::to_bits)
            );
            assert!(
                RuntimeRenderOptions::new(config).is_err(),
                "关闭模式也拒绝非法值"
            );
        }
    }
    for name in ["Disabled", "Geometric", "GeometricAndTexture"] {
        assert_eq!(name.parse::<SpecularAaMode>().unwrap().as_str(), name);
    }
    for name in ["geometric", "Unknown", "", "Taa"] {
        assert!(name.parse::<SpecularAaMode>().is_err());
    }
}
