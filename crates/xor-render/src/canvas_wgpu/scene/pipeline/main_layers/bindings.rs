//! 33..39只属于真实新增三槽族；原BGL保持，AO不伪加材质资源。
use super::super::bindings::{
    coated_material_entries, material_entries_with_statistics, specular_material_entries,
};
use std::num::NonZeroU64;
pub(in crate::canvas_wgpu::scene::pipeline) fn material_entries(
    device: &wgpu::Device,
    stats: bool,
    k: usize,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let coat = k & 1 != 0;
    let spec = k & 2 != 0;
    let glass = k & 4 != 0;
    let mut e = if glass {
        super::super::glass::bindings::material_entries(device, stats, coat, spec)
    } else if spec {
        specular_material_entries(device, stats, coat)
    } else if coat {
        coated_material_entries(device, stats)
    } else {
        material_entries_with_statistics(device, stats)
    };
    if k & 8 != 0 {
        e.push(wgpu::BindGroupLayoutEntry {
            binding: 33,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(176),
            },
            count: None,
        });
        for i in 0..3 {
            e.push(wgpu::BindGroupLayoutEntry {
                binding: 34 + i,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                },
                count: None,
            });
            e.push(wgpu::BindGroupLayoutEntry {
                binding: 37 + i,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            });
        }
    }
    if k & 128 != 0 {
        e.push(wgpu::BindGroupLayoutEntry {
            binding: 40,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
            },
            count: None,
        });
    }
    e
}
pub(in crate::canvas_wgpu::scene) fn material_layout(
    device: &wgpu::Device,
    stats: bool,
    k: usize,
) -> wgpu::BindGroupLayout {
    let e = material_entries(device, stats, k);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor actual surface-layers main material"),
        entries: &e,
    })
}
pub(in crate::canvas_wgpu::scene) fn controlled_material_layout(
    device: &wgpu::Device,
    stats: bool,
    k: usize,
) -> wgpu::BindGroupLayout {
    let mut entries = material_entries(device, stats, k);
    entries.push(crate::canvas_wgpu::scene::terrain::control::layout_entry());
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor controlled original material family"),
        entries: &entries,
    })
}
