//! 统计材质族核对实际基础细法线ABI与统计纹理；不足时在Buffer/PSO之前拒绝。
use super::{EnvironmentPipelineFlavor, ScenePipelines};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{ProductionRendererConfig, SpecularAaMode},
};

impl ScenePipelines {
    pub(in crate::canvas_wgpu) fn validate_normal_moment_limits(
        device: &wgpu::Device,
        config: &ProductionRendererConfig,
        flavor: EnvironmentPipelineFlavor,
    ) -> Result<(), CanvasRenderError> {
        if config.specular_aa != SpecularAaMode::GeometricAndTexture {
            return Ok(());
        }
        validate_limits(&device.limits(), device.features(), flavor)
    }
}

fn validate_limits(
    limits: &wgpu::Limits,
    features: wgpu::Features,
    flavor: EnvironmentPipelineFlavor,
) -> Result<(), CanvasRenderError> {
    let sampled = match flavor {
        EnvironmentPipelineFlavor::FullBindings => 12,
        EnvironmentPipelineFlavor::LegacyModes => 9,
    };
    let format = wgpu::TextureFormat::Rgba16Float.guaranteed_format_features(features);
    let supported = format
        .allowed_usages
        .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
        && format
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
    for (limit, required, available) in [
        (
            "max_bindings_per_bind_group",
            52_u64,
            u64::from(limits.max_bindings_per_bind_group),
        ),
        (
            "max_sampled_textures_per_shader_stage",
            sampled,
            u64::from(limits.max_sampled_textures_per_shader_stage),
        ),
        (
            "max_uniform_buffer_binding_size",
            288,
            limits.max_uniform_buffer_binding_size,
        ),
        ("Rgba16Float filterable sampling", 1, u64::from(supported)),
    ] {
        if available < required {
            return Err(CanvasRenderError::UnsupportedMaterialSampling {
                limit,
                required,
                available,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_statistics_actual_layout_limits_include_base_normal_binding() {
        let limits = wgpu::Limits {
            max_bindings_per_bind_group: 52,
            max_sampled_textures_per_shader_stage: 12,
            max_uniform_buffer_binding_size: 288,
            ..wgpu::Limits::downlevel_defaults()
        };
        validate_limits(
            &limits,
            wgpu::Features::empty(),
            EnvironmentPipelineFlavor::FullBindings,
        )
        .unwrap();
        for (name, weaker) in [
            (
                "max_bindings_per_bind_group",
                wgpu::Limits {
                    max_bindings_per_bind_group: 51,
                    ..limits.clone()
                },
            ),
            (
                "max_sampled_textures_per_shader_stage",
                wgpu::Limits {
                    max_sampled_textures_per_shader_stage: 11,
                    ..limits.clone()
                },
            ),
            (
                "max_uniform_buffer_binding_size",
                wgpu::Limits {
                    max_uniform_buffer_binding_size: 207,
                    ..limits.clone()
                },
            ),
        ] {
            assert!(
                matches!(validate_limits(&weaker, wgpu::Features::empty(), EnvironmentPipelineFlavor::FullBindings),
                Err(CanvasRenderError::UnsupportedMaterialSampling { limit, .. }) if limit == name)
            );
        }
        let legacy = wgpu::Limits {
            max_sampled_textures_per_shader_stage: 9,
            ..limits
        };
        validate_limits(
            &legacy,
            wgpu::Features::empty(),
            EnvironmentPipelineFlavor::LegacyModes,
        )
        .unwrap();
        assert!(validate_limits(
            &wgpu::Limits {
                max_sampled_textures_per_shader_stage: 8,
                ..legacy
            },
            wgpu::Features::empty(),
            EnvironmentPipelineFlavor::LegacyModes
        )
        .is_err());
    }
}
