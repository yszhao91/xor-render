//! 先按实际设备选择group2布局，低限制分支不声明HDR环境资源。
use super::super::environment::EnvironmentPipelineFlavor;
use std::num::NonZeroU64;

pub(super) fn lighting_layout(
    device: &wgpu::Device,
    flavor: EnvironmentPipelineFlavor,
    cascades: bool,
) -> wgpu::BindGroupLayout {
    lighting_layout_with_effects(device, flavor, cascades, false, false)
}
pub(in crate::canvas_wgpu::scene) fn lighting_layout_with_effects(
    device: &wgpu::Device,
    flavor: EnvironmentPipelineFlavor,
    cascades: bool,
    surface: bool,
    ao: bool,
) -> wgpu::BindGroupLayout {
    lighting_layout_with_local_shadows(device, flavor, cascades, surface, ao, false)
}
pub(in crate::canvas_wgpu::scene) fn lighting_layout_with_reflection_probes(
    device: &wgpu::Device,
    flavor: EnvironmentPipelineFlavor,
    cascades: bool,
    surface: bool,
    ao: bool,
    local_shadows: bool,
    probes: bool,
) -> wgpu::BindGroupLayout {
    let fragment = wgpu::ShaderStages::FRAGMENT;
    let mut entries = vec![
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: if cascades {
                    wgpu::TextureViewDimension::D2Array
                } else {
                    wgpu::TextureViewDimension::D2
                },
                sample_type: wgpu::TextureSampleType::Depth,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
    ];
    if flavor == EnvironmentPipelineFlavor::FullBindings {
        for (binding, dimension) in [
            (2, wgpu::TextureViewDimension::Cube),
            (3, wgpu::TextureViewDimension::Cube),
            (4, wgpu::TextureViewDimension::D2),
        ] {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: fragment,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: dimension,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            });
        }
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 5,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        });
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: fragment,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(if probes { 304 } else { 64 }),
            },
            count: None,
        });
    }
    if cascades {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 7,
            visibility: fragment,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(400),
            },
            count: None,
        });
    }
    if surface && flavor == EnvironmentPipelineFlavor::FullBindings {
        for (binding, dimension) in [
            (8, wgpu::TextureViewDimension::Cube),
            (9, wgpu::TextureViewDimension::D2),
        ] {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: fragment,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: dimension,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            });
        }
    }
    if ao {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 10,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
            },
            count: None,
        });
    }
    if ao
        && !surface
        && !local_shadows
        && !probes
        && super::super::cloud_volume::solar_supported(&device.limits())
    {
        let mut solar = *entries.last().expect("AO 绑定");
        solar.binding = 15;
        entries.push(solar);
        if super::super::surface_memo::supported(&device.limits()) {
            for binding in 16..19 {
                solar.binding = binding;
                entries.push(solar);
            }
        }
    }
    if local_shadows {
        entries.extend(super::lighting_layout_local::entries());
    }
    if probes {
        assert_eq!(flavor, EnvironmentPipelineFlavor::FullBindings);
        for binding in [13, 14] {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: fragment,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::Cube,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            });
        }
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor shadow and environment lighting layout"),
        entries: &entries,
    })
}

/// 旧调用不声明/创建局部探针资源。
pub(in crate::canvas_wgpu::scene) fn lighting_layout_with_local_shadows(
    device: &wgpu::Device,
    flavor: EnvironmentPipelineFlavor,
    cascades: bool,
    surface: bool,
    ao: bool,
    local_shadows: bool,
) -> wgpu::BindGroupLayout {
    lighting_layout_with_reflection_probes(
        device,
        flavor,
        cascades,
        surface,
        ao,
        local_shadows,
        false,
    )
}
