//! GPU对象与原texture账本票据不可分离；key别名共享同实际Texture而非重复计8WH。
use crate::{canvas_wgpu::resource_budget::ResourceLease, production::RenderLightmapAsset};
use std::{collections::HashMap, sync::Arc};
pub(in crate::canvas_wgpu::scene) struct LightmapOwner {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
    pub source: RenderLightmapAsset,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct LightmapCache {
    pub published_source: Option<xor_asset::LightmapBakeSourceProof>,
    pub published: bool,
    pub published_non_cad: bool,
    pub pending_qualification: bool,
    pub sample_owners: Vec<ResourceLease>,
    pub capacity_bytes: u64,
    pub resource_count: u32,
    pub stats: crate::production::LightmapFrameDiagnostics,
    pub graph_owners: Vec<ResourceLease>,
    pub graph_layout: Arc<crate::production::LightmapGraphLayout>,
    pub bindings: HashMap<String, (u64, [u8; 32], Arc<LightmapOwner>)>,
}
impl LightmapOwner {
    pub(super) fn new(
        device: &wgpu::Device,
        source: RenderLightmapAsset,
        lease: ResourceLease,
    ) -> Self {
        assert_eq!(
            lease.bytes(),
            u64::from(source.width()) * u64::from(source.height()) * 8
        );
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        #[cfg(test)]
        let usage = usage | wgpu::TextureUsages::COPY_SRC;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor static linear E/pi lightmap"),
            size: wgpu::Extent3d {
                width: source.width(),
                height: source.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            lease,
            source,
        }
    }
}
