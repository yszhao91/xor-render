//! 实际小Buffer约束下逐行MAP读取RGBA8/16F，不复制生产上传算法。
use super::*;

/// 回读也受实际小Buffer限制，逐行批次保留GPU源Texture对应外层paired owner。
pub(super) fn rows(
    texture: &wgpu::Texture,
    mip: u32,
    bpp: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let width = (texture.width() >> mip).max(1);
    let height = (texture.height() >> mip).max(1);
    let stride = (width * bpp).div_ceil(256) * 256;
    let batch = (device.limits().max_buffer_size / u64::from(stride)) as u32;
    let mut bytes = Vec::with_capacity((width * height * bpp) as usize);
    for first in (0..height).step_by(batch as usize) {
        let count = batch.min(height - first);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("环境小chunk逐行GPU回读"),
            size: u64::from(stride * count),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: first,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(count),
                },
            },
            wgpu::Extent3d {
                width,
                height: count,
                depth_or_array_layers: 1,
            },
        );
        let (tx, rx) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            tx.send(result).unwrap()
        });
        queue.submit([encoder.finish()]);
        support::frame::wait(device);
        rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        {
            let mapped = buffer.slice(..).get_mapped_range();
            for row in mapped.chunks_exact(stride as usize) {
                bytes.extend_from_slice(&row[..(width * bpp) as usize]);
            }
        }
        buffer.unmap();
    }
    bytes
}
