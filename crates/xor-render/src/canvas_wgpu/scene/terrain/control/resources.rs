//! 实际RGBA8线性单mip与原resident租约；Copy日志、绘制与旧帧都持相同分配证明。
use super::ControlSourceKey;
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct ControlTextureOwner {
    pub key: ControlSourceKey,
    pub(super) source: Arc<xor_asset::TerrainControlPayload>,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}
impl ControlTextureOwner {
    /// 仅修订号变化且逐字节相同，沿用同一物理分配。旧读者的逻辑版本不受影响。
    pub(super) fn rebind(
        &self,
        key: ControlSourceKey,
        source: Arc<xor_asset::TerrainControlPayload>,
    ) -> Arc<Self> {
        Arc::new(Self {
            key,
            source,
            texture: self.texture.clone(),
            view: self.view.clone(),
            lease: self.lease.clone(),
        })
    }
    pub(super) fn create(
        device: &wgpu::Device,
        key: ControlSourceKey,
        source: Arc<xor_asset::TerrainControlPayload>,
        pages: super::pages::Pages,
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
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = key.dimensions[0] as usize * 4;
        for (rows, dirty) in pages.spans {
            if dirty {
                let data = &source.rgba()[rows.start as usize * stride..rows.end as usize * stride];
                let _receipt = uploads.write_streaming_texture_rows(
                    encoder,
                    (&texture, &lease),
                    0,
                    data,
                    [key.dimensions[0], rows.end - rows.start],
                    rows.start,
                );
            } else {
                let old = pages.previous.as_ref().expect("未变页须持有上版");
                uploads.copy_control_rows(
                    encoder,
                    (&old.texture, &old.lease),
                    (&texture, &lease),
                    rows,
                );
            }
        }
        // 原MaterialTexture journal带实际target_lease，取消后重放仍守收费与Copy→read身份。
        uploads.retain_resource(lease.clone());
        let view = texture.create_view(&Default::default());
        Arc::new(Self {
            key,
            source,
            texture,
            view,
            lease,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
    }
}
