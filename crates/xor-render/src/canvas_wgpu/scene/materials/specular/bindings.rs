//! 真实两图族BG，保原base/coat双统计，不另造参数buffer或图片owner。
use super::super::{
    bindings::{binding_entries, texture_entry, unique_leases},
    coating::{CoatSamplingOwner, coated_binding_entries},
};
use super::{SpecSamplingKey, SpecSamplingOwner};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease,
        scene::textures::{TextureCache, TextureFallback},
    },
    production::RenderMaterialTextures,
};
#[expect(
    clippy::too_many_arguments,
    reason = "完整绑定借用原参数与独立采样层所有者，不将不同资源寿命合成第二个所有者"
)]
pub(in crate::canvas_wgpu::scene::materials) fn create_specular_binding(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: super::super::named::Buffers<'_>,
    coating: Option<&CoatSamplingOwner>,
    specular: &SpecSamplingOwner,
    cache: &TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let (entries, leases) =
        specular_binding_entries(buffers, coating, specular, cache, textures, storage);
    (
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor 真实高光双图材质族"),
            layout,
            entries: &entries,
        }),
        leases,
    )
}

/// 高光两图与玻璃复用同一低层entry目录，所有配对票据保持真分配。
pub(in crate::canvas_wgpu::scene::materials) fn specular_binding_entries<'a>(
    buffers: super::super::named::Buffers<'a>,
    coating: Option<&'a CoatSamplingOwner>,
    specular: &'a SpecSamplingOwner,
    cache: &'a TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
) -> (Vec<wgpu::BindGroupEntry<'a>>, Vec<ResourceLease>) {
    let spec = textures
        .specular
        .as_ref()
        .expect("实际贴图族有独立两槽描述");
    assert_eq!(
        specular.key,
        SpecSamplingKey::resolve(spec, None, Some(cache))
    );
    let (mut entries, old_leases) = if let Some(coat) = coating {
        coated_binding_entries(buffers, coat, cache, textures, storage)
    } else {
        binding_entries(buffers, cache, textures, storage)
    };
    let slots = [
        cache.binding(spec.factor.as_deref(), TextureFallback::WhiteLinear),
        cache.binding(spec.color.as_deref(), TextureFallback::WhiteSrgb),
    ];
    entries.push(wgpu::BindGroupEntry {
        binding: 23,
        resource: specular.buffer.as_entire_binding(),
    });
    let samplers = spec.samplers.resolved();
    for i in 0..2 {
        entries.push(texture_entry(24 + i as u32, slots[i].view));
        entries.push(wgpu::BindGroupEntry {
            binding: 26 + i as u32,
            resource: wgpu::BindingResource::Sampler(cache.material_sampler(samplers[i])),
        });
    }
    let leases = unique_leases(old_leases.iter().chain(slots.iter().map(|s| s.lease)));
    (entries, leases)
}
