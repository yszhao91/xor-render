//! Coated/CoatedStats资源的实际绑定；基础BG仍独立存在且共享同一参数owner。
use super::super::bindings::{binding_entries, texture_entry, unique_leases};
use super::{CoatSamplingKey, CoatSamplingOwner};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease,
        scene::textures::{TextureCache, TextureFallback},
    },
    production::RenderMaterialTextures,
};
pub(in crate::canvas_wgpu::scene::materials) fn create_coated_binding(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: super::super::named::Buffers<'_>,
    coating: &CoatSamplingOwner,
    cache: &TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let (entries, leases) = coated_binding_entries(buffers, coating, cache, textures, storage);
    (
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor 涂层及双normal统计材质"),
            layout,
            entries: &entries,
        }),
        leases,
    )
}
pub(in crate::canvas_wgpu::scene::materials) fn coated_binding_entries<'a>(
    buffers: super::super::named::Buffers<'a>,
    coating: &'a CoatSamplingOwner,
    cache: &'a TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
) -> (Vec<wgpu::BindGroupEntry<'a>>, Vec<ResourceLease>) {
    let coat = textures.clearcoat.as_ref().expect("活跃层拥有三槽描述");
    let flags = cache.normal_statistics_flags(coat.normal.as_deref());
    let expected = CoatSamplingKey::resolve(
        coat,
        None,
        Some(cache),
        coating.key.signature()[31] != 0,
        flags,
    );
    assert_eq!(coating.key, expected);
    let slots = [
        cache.binding(coat.factor.as_deref(), TextureFallback::WhiteLinear),
        cache.binding(coat.roughness.as_deref(), TextureFallback::WhiteLinear),
        cache.binding(coat.normal.as_deref(), TextureFallback::FlatNormal),
    ];
    let statistics = cache.normal_statistics_binding(coat.normal.as_deref());
    assert_eq!(flags, statistics.as_ref().map_or(0, |p| p.flags));
    let (mut entries, base_leases) = binding_entries(buffers, cache, textures, storage);
    entries.push(wgpu::BindGroupEntry {
        binding: 14,
        resource: coating.buffer.as_entire_binding(),
    });
    let samplers = coat.samplers.resolved();
    for i in 0..3 {
        entries.push(texture_entry(15 + i as u32, slots[i].view));
        entries.push(wgpu::BindGroupEntry {
            binding: 18 + i as u32,
            resource: wgpu::BindingResource::Sampler(cache.material_sampler(samplers[i])),
        });
    }
    if let Some(pair) = &statistics {
        for (i, view) in pair.views.into_iter().enumerate() {
            entries.push(texture_entry(21 + i as u32, view));
        }
    }
    let leases = unique_leases(
        base_leases
            .iter()
            .chain(slots.iter().map(|s| s.lease))
            .chain(statistics.as_ref().into_iter().flat_map(|p| p.leases)),
    );
    (entries, leases)
}
