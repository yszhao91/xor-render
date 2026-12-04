//! CPU纯准入与结构化错误：实际初始化使用同一入口，任何资源创建先于此检查被禁止。
use super::*;
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{SpecularAaMode, SpecularAaSettings},
};

#[test]
fn specular_initialization_rejects_dormant_invalid_before_sanitization() {
    for mode in [SpecularAaMode::Disabled, SpecularAaMode::Geometric] {
        for bad in [f32::NAN, f32::INFINITY, -0.01, 0.251] {
            let config = ProductionRendererConfig {
                specular_aa: mode,
                specular_aa_settings: SpecularAaSettings {
                    screen_space_variance: bad,
                    ..Default::default()
                },
                ..Default::default()
            };
            for actual in [config, config.sanitized()] {
                assert!(matches!(
                    SceneRenderer::validate_specular_aa(actual),
                    Err(CanvasRenderError::InvalidSpecularAa {
                        field: "specular_aa_settings.screen_space_variance",
                        ..
                    })
                ));
            }
        }
    }
    assert!(SceneRenderer::validate_specular_aa(ProductionRendererConfig::default()).is_ok());
}
