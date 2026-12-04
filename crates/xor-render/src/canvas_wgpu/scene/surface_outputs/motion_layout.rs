//! 运动输入沿当前source寻址；不增加实例属性或Scene Uniform ABI。
use std::num::NonZeroU64;

pub(super) const SOURCE_STRIDE: u64 = 144;
pub(super) const VIEW_SIZE: u64 = 128;

pub(super) fn create(device: &wgpu::Device, ids: bool) -> wgpu::BindGroupLayout {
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
    if ids {
        entries.insert(0, storage_entry(9, 4));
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
