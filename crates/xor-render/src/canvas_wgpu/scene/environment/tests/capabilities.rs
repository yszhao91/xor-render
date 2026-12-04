use super::super::capabilities::{
    EnvironmentCapabilities, EnvironmentPipelineFlavor, projection_format_supported,
};
use super::capabilities;

#[test]
fn disabling_hdr_keeps_supported_fallback_layout() {
    let capabilities = capabilities().with_hdr_enabled(false);
    assert!(capabilities.sampling_supported);
    assert_eq!(
        capabilities.flavor(),
        EnvironmentPipelineFlavor::FullBindings
    );
    assert!(capabilities.require_cook().is_err());
}

#[test]
fn insufficient_requested_sampling_limits_select_legacy_before_layout_creation() {
    for limits in [
        wgpu::Limits {
            max_bind_groups: 3,
            ..Default::default()
        },
        wgpu::Limits {
            max_sampled_textures_per_shader_stage: 8,
            ..Default::default()
        },
        wgpu::Limits {
            max_samplers_per_shader_stage: 2,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffers_per_shader_stage: 2,
            ..Default::default()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 6,
            ..Default::default()
        },
        wgpu::Limits {
            max_texture_array_layers: 5,
            ..Default::default()
        },
        wgpu::Limits {
            max_buffer_size: 63,
            ..Default::default()
        },
    ] {
        let capabilities = EnvironmentCapabilities::new(limits, wgpu::Features::empty());
        assert!(!capabilities.sampling_supported);
        assert!(!capabilities.cook_supported);
        assert_eq!(
            capabilities.flavor(),
            EnvironmentPipelineFlavor::LegacyModes
        );
    }
}

#[test]
fn sampling_can_work_without_requested_compute_capability() {
    for limits in [
        wgpu::Limits {
            max_storage_textures_per_shader_stage: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_storage_textures_per_shader_stage: 1,
            ..Default::default()
        },
        wgpu::Limits {
            max_dynamic_uniform_buffers_per_pipeline_layout: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_invocations_per_workgroup: 63,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_workgroups_per_dimension: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_texture_dimension_2d: 128,
            ..Default::default()
        },
    ] {
        let capabilities = EnvironmentCapabilities::new(limits, wgpu::Features::empty());
        assert!(capabilities.sampling_supported);
        assert_eq!(
            capabilities.flavor(),
            EnvironmentPipelineFlavor::FullBindings
        );
        assert!(!capabilities.cook_supported);
        assert!(capabilities.require_cook().is_err());
    }
}

#[test]
fn rgba32f_projection_requires_both_usages_but_never_filterability() {
    let required = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING;
    let guaranteed =
        wgpu::TextureFormat::Rgba32Float.guaranteed_format_features(wgpu::Features::empty());
    assert!(guaranteed.allowed_usages.contains(required));
    assert!(
        !guaranteed
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
    );
    assert!(projection_format_supported(&guaranteed));
    // FILTERABLE不能弥补缺失的读/写usage；Projection只使用textureLoad。
    for usages in [
        wgpu::TextureUsages::TEXTURE_BINDING,
        wgpu::TextureUsages::STORAGE_BINDING,
    ] {
        let invalid = wgpu::TextureFormatFeatures {
            allowed_usages: usages,
            flags: wgpu::TextureFormatFeatureFlags::FILTERABLE,
        };
        assert!(!projection_format_supported(&invalid));
    }
    let unfiltered = wgpu::TextureFormatFeatures {
        allowed_usages: required,
        flags: wgpu::TextureFormatFeatureFlags::empty(),
    };
    assert!(projection_format_supported(&unfiltered));
}
