use super::super::{images::ImageRead, owner::BufferOwner};
use crate::canvas_wgpu::uploads::DeferredStaging;
use std::sync::{Arc, Mutex};
pub(in crate::canvas_wgpu::compute) fn buffers(
    encoder: &mut wgpu::CommandEncoder,
    buffers: &[BufferOwner],
    uploads: &[Arc<Mutex<DeferredStaging>>],
) {
    for (upload, target) in uploads.iter().zip(buffers) {
        upload
            .lock()
            .expect("私有暂存锁")
            .copy_to(encoder, &target.buffer);
    }
}
pub(in crate::canvas_wgpu::compute) fn textures<'a>(
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::Buffer,
    reads: &[ImageRead],
    texture: impl Fn(usize) -> &'a wgpu::Texture,
) {
    for r in reads {
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: texture(r.texture),
                mip_level: r.mip,
                origin: wgpu::Origin3d {
                    x: r.origin[0],
                    y: r.origin[1],
                    z: r.origin[2],
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: target,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: r.staging_offset,
                    bytes_per_row: Some(r.pitch),
                    rows_per_image: Some(r.extent[1]),
                },
            },
            wgpu::Extent3d {
                width: r.extent[0],
                height: r.extent[1],
                depth_or_array_layers: r.extent[2],
            },
        );
    }
}
