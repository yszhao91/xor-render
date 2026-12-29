//! 运动输入沿当前source寻址；不增加实例属性或Scene Uniform ABI。
use std::num::NonZeroU64;

pub(super) const SOURCE_STRIDE: u64 = 144;
pub(super) const VIEW_SIZE: u64 = 128;

pub(super) fn create(device: &wgpu::Device, ids: bool) -> wgpu::BindGroupLayout {
    layout(device, ids, false, false)
}

/// 仅胜出片元的光栅管线增加身份纹理，预写管线不能同时采样自身输出。
pub(in crate::canvas_wgpu::scene) fn create_with_wind(
    device: &wgpu::Device,
    count: bool,
) -> wgpu::BindGroupLayout {
    layout(device, true, true, count)
}
fn layout(device: &wgpu::Device, ids: bool, wind: bool, count: bool) -> wgpu::BindGroupLayout {
    let mut entries = vec![
        storage_entry(10, SOURCE_STRIDE),
        wgpu::BindGroupLayoutEntry {
            binding: 11,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: NonZeroU64::new(VIEW_SIZE),
            },
            count: None,
        },
        storage_entry(12, 4),
    ];
    if super::phase_pages::enabled(device) {
        entries.push(super::phase_pages::entry());
    }
    if ids {
        entries.insert(0, storage_entry(9, 4));
    }
    if wind {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 13,
            visibility: wgpu::ShaderStages::FRAGMENT,
            count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        });
    }
    if count {
        entries.push(super::wind_counts::entry());
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor submitted motion input layout"),
        entries: &entries,
    })
}
fn storage_entry(binding: u32, bytes: u64) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(bytes),
        },
        count: None,
    }
}
