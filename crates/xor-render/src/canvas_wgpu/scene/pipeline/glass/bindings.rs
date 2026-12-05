//! 实际新增5条材质绑定及group3屏幕背景/逐draw度量；不隐删两normal统计。
use super::super::bindings::{
    coated_material_entries, material_entries_with_statistics, specular_material_entries,
};
use std::num::NonZeroU64;
fn uniform(binding: u32, size: u64, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}
fn texture(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}
fn sampler(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}
pub(super) fn material_layout(
    device: &wgpu::Device,
    stats: bool,
    coat: bool,
    spec: bool,
) -> wgpu::BindGroupLayout {
    let entries = material_entries(device, stats, coat, spec);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor true glass material"),
        entries: &entries,
    })
}

pub(in crate::canvas_wgpu::scene::pipeline) fn material_entries(
    device: &wgpu::Device,
    stats: bool,
    coat: bool,
    spec: bool,
) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut entries = if spec {
        specular_material_entries(device, stats, coat)
    } else if coat {
        coated_material_entries(device, stats)
    } else {
        material_entries_with_statistics(device, stats)
    };
    entries.extend([
        uniform(28, 128, false),
        texture(29, true),
        texture(30, true),
        sampler(31),
        sampler(32),
    ]);
    entries
}
pub(in crate::canvas_wgpu::scene::pipeline) fn background_layout(
    device: &wgpu::Device,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor 同view不可变opaque背景"),
        entries: &[
            texture(0, true),
            texture(1, false),
            sampler(2),
            uniform(3, 32, true),
            uniform(4, 64, true),
        ],
    })
}
