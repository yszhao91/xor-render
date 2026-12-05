//! 场景、材质与阴影资源布局。
use std::num::NonZeroU64;

mod scene;
pub(in crate::canvas_wgpu::scene::pipeline) use scene::uniform_layout;
pub(in crate::canvas_wgpu::scene) use scene::uniform_layout_with_wind;

pub(super) fn material_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    material_layout_with_statistics(device, false)
}

pub(super) fn material_layout_with_statistics(
    device: &wgpu::Device,
    statistics: bool,
) -> wgpu::BindGroupLayout {
    let entries = if statistics {
        material_entries_with_statistics(device, true)
    } else {
        material_entries(device)
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor production material layout"),
        entries: &entries,
    })
}

pub(super) fn material_entries(device: &wgpu::Device) -> Vec<wgpu::BindGroupLayoutEntry> {
    material_entries_with_statistics(device, false)
}

pub(super) fn material_entries_with_statistics(
    device: &wgpu::Device,
    statistics: bool,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: if super::super::instance_binding::storage_instances(device) {
                wgpu::BufferBindingType::Storage { read_only: true }
            } else {
                wgpu::BufferBindingType::Uniform
            },
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(
                crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
            ),
        },
        count: None,
    }];
    entries.push(super::super::materials::named::layout_entry(
        super::super::instance_binding::storage_instances(device),
    ));
    entries.extend((1..=5).map(texture_layout_entry));
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 6,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    });
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 7,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(288),
        },
        count: None,
    });
    entries.extend((8..=11).map(|binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }));
    if statistics {
        entries.extend((12..=13).map(texture_layout_entry));
    }
    entries.extend(super::super::terrain::surface_normals::layout_entries());
    entries
}

pub(super) fn coated_material_layout(
    device: &wgpu::Device,
    statistics: bool,
) -> wgpu::BindGroupLayout {
    let entries = coated_material_entries(device, statistics);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor Coated/CoatedStats真实19/23条目"),
        entries: &entries,
    })
}

pub(super) fn texture_layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            multisampled: false,
            view_dimension: wgpu::TextureViewDimension::D2,
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
        },
        count: None,
    }
}

pub(super) fn layout(
    device: &wgpu::Device,
    label: &str,
    layouts: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    let layouts = layouts.iter().copied().map(Some).collect::<Vec<_>>();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    })
}

pub(super) fn coated_material_entries(
    device: &wgpu::Device,
    statistics: bool,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = material_entries_with_statistics(device, statistics);
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 14,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(176),
        },
        count: None,
    });
    entries.extend((15..=17).map(texture_layout_entry));
    entries.extend((18..=20).map(|binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }));
    if statistics {
        entries.extend((21..=22).map(texture_layout_entry));
    }
    entries
}

pub(super) fn specular_material_layout(
    device: &wgpu::Device,
    statistics: bool,
    coated: bool,
) -> wgpu::BindGroupLayout {
    let entries = specular_material_entries(device, statistics, coated);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor 按需17/19/24/28高光双图布局"),
        entries: &entries,
    })
}

pub(super) fn specular_material_entries(
    device: &wgpu::Device,
    statistics: bool,
    coated: bool,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = if coated {
        coated_material_entries(device, statistics)
    } else {
        material_entries_with_statistics(device, statistics)
    };
    entries.push(wgpu::BindGroupLayoutEntry {
        binding: 23,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(128),
        },
        count: None,
    });
    entries.extend((24..=25).map(texture_layout_entry));
    entries.extend((26..=27).map(|binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }));
    entries
}
