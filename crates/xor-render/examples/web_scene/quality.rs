//! 示例质量只装配生产配置；不在浏览器另写AA或改作者材质。
use xor_render::production::{
    ProductionRendererConfig, SceneMsaaMode, SpatialAaMode, SpecularAaMode,
};

pub(crate) fn config(
    fxaa: bool,
    geometric_aa: bool,
    sample_shading: bool,
) -> ProductionRendererConfig {
    ProductionRendererConfig {
        default_directional_light_when_empty: false,
        scene_msaa: if sample_shading {
            SceneMsaaMode::Msaa4xSampleShading
        } else {
            SceneMsaaMode::Msaa4x
        },
        spatial_aa: if fxaa {
            SpatialAaMode::Fxaa
        } else {
            SpatialAaMode::Disabled
        },
        specular_aa: if geometric_aa {
            SpecularAaMode::Geometric
        } else {
            SpecularAaMode::Disabled
        },
        ..ProductionRendererConfig::default()
    }
}
