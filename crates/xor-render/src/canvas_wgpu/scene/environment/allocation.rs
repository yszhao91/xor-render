//! 每实际分配必须消费等额票据；无无票据生产构造器。
use super::{EnvironmentBufferBinding, EnvironmentTextureBinding};
use crate::{canvas_wgpu::resource_budget::ResourceLease, production::EnvironmentParameters};

pub(super) fn texture(
    device: &wgpu::Device,
    label: &str,
    extent: [u32; 2],
    layers: u32,
    mips: u32,
    usage: wgpu::TextureUsages,
    lease: ResourceLease,
) -> EnvironmentTextureBinding {
    let bytes = super::layout::texture_bytes(extent, layers, mips).expect("布局已验证");
    assert_eq!(lease.bytes(), bytes, "实际环境Texture需等额票据");
    #[cfg(test)]
    let usage = usage | wgpu::TextureUsages::COPY_SRC;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: extent[0],
            height: extent[1],
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(if layers == 6 {
            wgpu::TextureViewDimension::Cube
        } else {
            wgpu::TextureViewDimension::D2
        }),
        ..Default::default()
    });
    EnvironmentTextureBinding {
        texture,
        view,
        lease,
    }
}

pub(super) fn params(
    device: &wgpu::Device,
    value: &EnvironmentParameters,
    lease: ResourceLease,
) -> EnvironmentBufferBinding {
    assert_eq!(lease.bytes(), 64);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor environment 64B parameters"),
        size: 64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: true,
    });
    buffer
        .slice(..)
        .get_mapped_range_mut()
        .copy_from_slice(bytemuck::bytes_of(value));
    buffer.unmap();
    EnvironmentBufferBinding { buffer, lease }
}

/// 两张grid使用非过滤RGBA32F单mip D2Array，预权重不经过half舍入。
pub(super) fn projection(
    device: &wgpu::Device,
    label: &str,
    lease: ResourceLease,
) -> EnvironmentTextureBinding {
    use super::layout::{EnvironmentLayout, PROJECTION_SIZE};
    assert_eq!(
        lease.bytes(),
        EnvironmentLayout::projection_bytes().expect("投影布局已验证")
    );
    let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
    #[cfg(test)]
    let usage = usage | wgpu::TextureUsages::COPY_SRC;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: PROJECTION_SIZE,
            height: PROJECTION_SIZE,
            depth_or_array_layers: 6,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    EnvironmentTextureBinding {
        texture,
        view,
        lease,
    }
}

/// HDR参数必须在encoder中真实Copy，才能属于取消/NoRender可重放的上传日志。
pub(super) fn pending_params(
    device: &wgpu::Device,
    lease: ResourceLease,
) -> EnvironmentBufferBinding {
    assert_eq!(lease.bytes(), 64);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor environment copied 64B parameters"),
        size: 64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    EnvironmentBufferBinding { buffer, lease }
}

pub(super) fn cube_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Xor environment explicit LOD sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 1,
        ..Default::default()
    })
}

pub(super) fn panorama_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Xor environment panorama periodic sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

pub(super) fn single_mip_view(
    texture: &wgpu::Texture,
    mip: u32,
    dimension: wgpu::TextureViewDimension,
) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("Xor environment exact mip scope"),
        dimension: Some(dimension),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some(if dimension == wgpu::TextureViewDimension::D2 {
            1
        } else {
            6
        }),
        ..Default::default()
    })
}
