//! 实际RGBA8线性单mip与原resident租约；Copy日志、绘制与旧帧都持相同分配证明。
use super::ControlSourceKey;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct ControlTextureOwner {
    pub key: ControlSourceKey,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}
impl ControlTextureOwner {
    pub(super) fn create(
        device: &wgpu::Device,
        key: ControlSourceKey,
        source: &xor_asset::TerrainControlPayload,
        lease: ResourceLease,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> Arc<Self> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor 原Data地表控制RGBA8线性单mip"),
            size: wgpu::Extent3d {
                width: key.dimensions[0],
                height: key.dimensions[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let _receipt = uploads.write_streaming_texture_rows(
            encoder,
            (&texture, &lease),
            0,
            source.rgba(),
            key.dimensions,
            0,
        );
        // 原MaterialTexture journal带实际target_lease，取消后重放仍守收费与Copy→read身份。
        uploads.retain_resource(lease.clone());
        let view = texture.create_view(&Default::default());
        Arc::new(Self {
            key,
            texture,
            view,
            lease,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
    }
}
