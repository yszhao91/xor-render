//! 基础BG的创建仍共用同一槽解析；地形仅替换其正式的两个派生槽。
use super::{RenderMaterialTextures, ResourceLease, TextureCache, binding_entries};
use crate::canvas_wgpu::scene::terrain::surface_normals::{
    NormalBindingOwner, entries as normal_entries,
};
#[expect(
    clippy::too_many_arguments,
    reason = "基础PBR原创建合同显式借入可选地形owner，不另建材质资源解析"
)]
pub(in crate::canvas_wgpu::scene::materials) fn create_binding_with_normal(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: super::super::named::Buffers<'_>,
    cache: &TextureCache,
    textures: &RenderMaterialTextures,
    storage: bool,
    label: &str,
    normal: Option<&NormalBindingOwner>,
) -> (wgpu::BindGroup, Vec<ResourceLease>) {
    let (mut entries, texture_leases) = binding_entries(buffers, cache, textures, storage);
    if let Some(normal) = normal {
        entries.retain(|entry| entry.binding != 50 && entry.binding != 51);
        let fallback = cache.binding(None, super::TextureFallback::FlatNormal);
        entries.extend(normal_entries(
            Some(normal),
            fallback.view,
            &buffers.1.buffer,
        ));
    }
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    });
    (bind_group, texture_leases)
}
