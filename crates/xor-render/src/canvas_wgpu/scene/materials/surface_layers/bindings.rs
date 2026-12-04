//! 一份真实entry目录组合旧base/coat/spec/glass再追加三槽，无第二图像所有者。
use super::super::{
    bindings::{GpuMaterial, binding_entries, texture_entry, unique_leases},
    coating::coated_binding_entries,
    glass::{GlassBindingInputs, glass_binding_entries},
    specular::specular_binding_entries,
};
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceLease,
        scene::textures::{TextureCache, TextureFallback},
    },
    production::RenderMaterialTextures,
};
#[expect(
    clippy::too_many_arguments,
    reason = "同版参数、独立三类采样owner、纹理缓存及实际主图族分别借用"
)]
pub(super) fn create(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    parameters: &wgpu::Buffer,
    m: &GpuMaterial,
    cache: &TextureCache,
    t: &RenderMaterialTextures,
    storage: bool,
    glass_pass: bool,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let (entries, leases) = entries(parameters, m, cache, t, storage, glass_pass);
    (
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor actual anisotropy/sheeen main binding"),
            layout,
            entries: &entries,
        }),
        leases,
    )
}
/// Lightmap复用同实际族entry与票据；不再复制第二套三图采样装配。
pub(in crate::canvas_wgpu::scene::materials) fn entries<'a>(
    parameters: &'a wgpu::Buffer,
    m: &'a GpuMaterial,
    cache: &'a TextureCache,
    t: &'a RenderMaterialTextures,
    storage: bool,
    glass_pass: bool,
) -> (Vec<wgpu::BindGroupEntry<'a>>, Vec<ResourceLease>) {
    let (mut entries, old) = if let Some(glass) = m.glass.as_ref().filter(|_| glass_pass) {
        glass_binding_entries(GlassBindingInputs {
            parameters,
            base: &m.sampling,
            named: &m.named,
            descriptor: m.named_descriptor,
            coat: m.coating.as_deref(),
            specular: m.specular.as_deref(),
            glass,
            cache,
            textures: t,
            storage,
        })
    } else if let Some(spec) = &m.specular {
        specular_binding_entries(
            (parameters, &m.sampling, &m.named, m.named_descriptor),
            m.coating.as_deref(),
            spec,
            cache,
            t,
            storage,
        )
    } else if let Some(coat) = &m.coating {
        coated_binding_entries(
            (parameters, &m.sampling, &m.named, m.named_descriptor),
            coat,
            cache,
            t,
            storage,
        )
    } else {
        binding_entries(
            (parameters, &m.sampling, &m.named, m.named_descriptor),
            cache,
            t,
            storage,
        )
    };
    let owner = m.layers.as_ref().expect("实际新增层已纯准入128B");
    let key = super::SurfaceLayerKey::new(t);
    assert_eq!(
        owner.key,
        super::LayerSamplingKey::resolve(&key, None, Some(cache))
    );
    let fallbacks = [
        TextureFallback::WhiteLinear,
        TextureFallback::WhiteSrgb,
        TextureFallback::WhiteLinear,
    ];
    let slots =
        std::array::from_fn::<_, 3, _>(|i| cache.binding(key.names[i].as_deref(), fallbacks[i]));
    entries.push(wgpu::BindGroupEntry {
        binding: 33,
        resource: owner.buffer.as_entire_binding(),
    });
    for (i, slot) in slots.iter().enumerate() {
        entries.push(texture_entry(34 + i as u32, slot.view));
        entries.push(wgpu::BindGroupEntry {
            binding: 37 + i as u32,
            resource: wgpu::BindingResource::Sampler(cache.material_sampler(key.samplers[i])),
        });
    }
    let leases = unique_leases(old.iter().chain(slots.iter().map(|s| s.lease)));
    (entries, leases)
}
