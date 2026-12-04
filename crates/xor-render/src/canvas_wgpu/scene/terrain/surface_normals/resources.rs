//! 纹理与矩阵具有独立 allocation 身份；旧已编码帧保留原版本凭证。
use super::source::{NormalSourceKey, SURFACE_UNIFORM_BYTES, SurfaceTransform};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct NormalTextureOwner {
    pub key: NormalSourceKey,
    pub _texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}
pub(in crate::canvas_wgpu::scene) struct NormalBindingOwner {
    pub texture: Arc<NormalTextureOwner>,
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
    pub transform: SurfaceTransform,
}
impl NormalTextureOwner {
    pub(super) fn create(
        device: &wgpu::Device,
        key: NormalSourceKey,
        dimensions: [u32; 2],
        lease: ResourceLease,
        data: &[u8],
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> Arc<Self> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor 同源地形 RGBA32F 细法线/高程"),
            size: wgpu::Extent3d {
                width: dimensions[0],
                height: dimensions[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        uploads.write_rgba32f_mip(encoder, (&texture, &lease), 0, data, dimensions);
        uploads.retain_frame_resource(lease.clone());
        let view = texture.create_view(&Default::default());
        Arc::new(Self {
            key,
            _texture: texture,
            view,
            lease,
        })
    }
}
impl NormalBindingOwner {
    pub(super) fn create(
        device: &wgpu::Device,
        texture: Arc<NormalTextureOwner>,
        transform: SurfaceTransform,
        lease: ResourceLease,
    ) -> Arc<Self> {
        debug_assert!(transform.iter().flatten().all(|v| v.is_finite()));
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor 地形细表面对象矩阵/跨度"),
            size: SURFACE_UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .copy_from_slice(bytemuck::cast_slice(&transform));
        buffer.unmap();
        Arc::new(Self {
            texture,
            buffer,
            lease,
            transform,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
        uploads.retain_frame_resource(self.texture.lease.clone());
    }
}
