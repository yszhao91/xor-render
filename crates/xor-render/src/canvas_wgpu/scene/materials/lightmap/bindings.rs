//! 沿原五/coat/spec/glass/surface entries追加一张真实HDR图，不伪造别名票据。
use super::super::{
    bindings::{GpuMaterial, binding_entries, texture_entry, unique_leases},
    coating::coated_binding_entries,
    glass::{GlassBindingInputs, glass_binding_entries},
    specular::specular_binding_entries,
};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::textures::TextureCache};
#[expect(
    clippy::too_many_arguments,
    reason = "同版参数/材质族/源纹理与actual pass分别借用"
)]
pub(super) fn create(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
    material: &GpuMaterial,
    cache: &TextureCache,
    key: &super::super::MaterialBindingKey,
    storage: bool,
    glass: bool,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let textures = key.textures();
    let (mut entries, old) = if material.layers.is_some() {
        super::super::surface_layers::bindings::entries(
            params, material, cache, &textures, storage, glass,
        )
    } else if let Some(g) = material.glass.as_ref().filter(|_| glass) {
        glass_binding_entries(GlassBindingInputs {
            parameters: params,
            base: &material.sampling,
            named: &material.named,
            descriptor: material.named_descriptor,
            coat: material.coating.as_deref(),
            specular: material.specular.as_deref(),
            glass: g,
            cache,
            textures: &textures,
            storage,
        })
    } else if let Some(s) = &material.specular {
        specular_binding_entries(
            (
                params,
                &material.sampling,
                &material.named,
                material.named_descriptor,
            ),
            material.coating.as_deref(),
            s,
            cache,
            &textures,
            storage,
        )
    } else if let Some(c) = &material.coating {
        coated_binding_entries(
            (
                params,
                &material.sampling,
                &material.named,
                material.named_descriptor,
            ),
            c,
            cache,
            &textures,
            storage,
        )
    } else {
        binding_entries(
            (
                params,
                &material.sampling,
                &material.named,
                material.named_descriptor,
            ),
            cache,
            &textures,
            storage,
        )
    };
    let lm = key.lightmap().expect("实际Lightmap族");
    let (revision, digest, owner) = cache
        .lightmaps
        .bindings
        .get(&lm.key)
        .expect("实际Ready源已先commit");
    assert_eq!((*revision, *digest), (lm.revision, lm.content_id));
    entries.push(texture_entry(40, &owner.view));
    let leases = unique_leases(old.iter().chain(std::iter::once(&owner.lease)));
    (
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Xor actual static HDR lightmap"),
            layout,
            entries: &entries,
        }),
        leases,
    )
}
