//! 真正写入Scene Uniform的相同参数函数；验证逐profile策略及旧xy偏移不变。
use super::*;
use crate::{
    canvas::{PhysicalCanvasRect, RenderCanvasProfile},
    production::{ProductionRendererConfig, SpecularAaMode, SpecularAaSettings},
};

#[test]
fn specular_viewport_parameters_preserve_xy_abi_and_disable_cad() {
    assert_eq!(super::super::parameters::SCENE_PARAMS_SIZE, 768);
    assert_eq!(super::super::parameters::SCENE_PARAMS_ABI_VERSION, 15);
    assert_eq!(
        std::mem::offset_of!(super::super::SceneParams, viewport_origin),
        416
    );
    let rect = PhysicalCanvasRect::new(37, 23, 128, 96);
    for settings in [
        SpecularAaSettings::default(),
        SpecularAaSettings {
            screen_space_variance: 0.0,
            threshold: 1.0,
        },
    ] {
        for mode in [
            SpecularAaMode::Disabled,
            SpecularAaMode::Geometric,
            SpecularAaMode::GeometricAndTexture,
        ] {
            let config = ProductionRendererConfig {
                specular_aa: mode,
                specular_aa_settings: settings,
                ..Default::default()
            };
            for profile in [
                RenderCanvasProfile::Scene3D,
                RenderCanvasProfile::Game,
                RenderCanvasProfile::Cad,
            ] {
                let actual = specular_viewport(config, profile, rect);
                assert_eq!(&actual[..2], &[37.0, 23.0]);
                let expected =
                    if mode != SpecularAaMode::Disabled && profile != RenderCanvasProfile::Cad {
                        settings.values()
                    } else {
                        [0.0; 2]
                    };
                assert_eq!(
                    [actual[2], actual[3]].map(f32::to_bits),
                    expected.map(f32::to_bits)
                );
            }
        }
    }
}
