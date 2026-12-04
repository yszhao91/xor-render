//! 50/51 不占用原清漆/透射/光照图槽；无地形时借原 1×1 fallback，不分配大图。
use super::{NormalBindingOwner, SURFACE_UNIFORM_BYTES};
use std::num::NonZeroU64;
pub(in crate::canvas_wgpu::scene) fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 50,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                multisampled: false,
                view_dimension: wgpu::TextureViewDimension::D2,
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 51,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(SURFACE_UNIFORM_BYTES),
            },
            count: None,
        },
    ]
}
pub(in crate::canvas_wgpu::scene) fn entries<'a>(
    owner: Option<&'a NormalBindingOwner>,
    fallback: &'a wgpu::TextureView,
    sampling: &'a wgpu::Buffer,
) -> [wgpu::BindGroupEntry<'a>; 2] {
    [
        wgpu::BindGroupEntry {
            binding: 50,
            resource: wgpu::BindingResource::TextureView(
                owner.map_or(fallback, |o| &o.texture.view),
            ),
        },
        wgpu::BindGroupEntry {
            binding: 51,
            resource: owner.map_or(sampling, |o| &o.buffer).as_entire_binding(),
        },
    ]
}
