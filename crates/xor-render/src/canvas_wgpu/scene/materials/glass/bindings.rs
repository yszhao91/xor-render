//! 完整glass族组合实际base/coat/spec/两玻璃槽，Surface和Mask保留基础BG。
use super::super::{
    bindings::{binding_entries, texture_entry, unique_leases},
    coating::{CoatSamplingOwner, coated_binding_entries},
    sampling::SamplingOwner,
    specular::{SpecSamplingOwner, specular_binding_entries},
};
use super::{GlassSamplingKey, GlassSamplingOwner};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease,
        scene::textures::{TextureCache, TextureFallback},
    },
    production::RenderMaterialTextures,
};
pub(in crate::canvas_wgpu::scene::materials) struct GlassBindingInputs<'a> {
    pub parameters: &'a wgpu::Buffer,
    pub named: &'a super::super::named::BankOwner,
    pub descriptor: [u32; 4],
    pub base: &'a SamplingOwner,
    pub coat: Option<&'a CoatSamplingOwner>,
    pub specular: Option<&'a SpecSamplingOwner>,
    pub glass: &'a GlassSamplingOwner,
    pub cache: &'a TextureCache,
    pub textures: &'a RenderMaterialTextures,
    pub storage: bool,
}
pub(in crate::canvas_wgpu::scene::materials) fn create_glass_binding(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    i: GlassBindingInputs<'_>,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let (entries, leases) = glass_binding_entries(i);
    (
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor 不可变玻璃材质族"),
            layout,
            entries: &entries,
        }),
        leases,
    )
}
pub(in crate::canvas_wgpu::scene::materials) fn glass_binding_entries(
    i: GlassBindingInputs<'_>,
) -> (Vec<wgpu::BindGroupEntry<'_>>, Vec<ResourceLease>) {
    let key = super::GlassBindingKey::new(i.textures);
    assert_eq!(
        i.glass.key,
        GlassSamplingKey::resolve(&key, None, Some(i.cache))
    );
    let buffers = (i.parameters, i.base, i.named, i.descriptor);
    let (mut entries, old) = if let Some(spec) = i.specular {
        specular_binding_entries(buffers, i.coat, spec, i.cache, i.textures, i.storage)
    } else if let Some(coat) = i.coat {
        coated_binding_entries(buffers, coat, i.cache, i.textures, i.storage)
    } else {
        binding_entries(buffers, i.cache, i.textures, i.storage)
    };
    let slots = key
        .names
        .each_ref()
        .map(|v| i.cache.binding(v.as_deref(), TextureFallback::WhiteLinear));
    entries.push(wgpu::BindGroupEntry {
        binding: 28,
        resource: i.glass.buffer.as_entire_binding(),
    });
    for (index, slot) in slots.iter().enumerate() {
        entries.push(texture_entry(29 + index as u32, slot.view));
        entries.push(wgpu::BindGroupEntry {
            binding: 31 + index as u32,
            resource: wgpu::BindingResource::Sampler(i.cache.material_sampler(key.samplers[index])),
        });
    }
    let leases = unique_leases(old.iter().chain(slots.iter().map(|s| s.lease)));
    (entries, leases)
}
