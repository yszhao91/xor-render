//! 全部Cube mip/face只用一个小回读owner；回读不改变生产资源和票据。
use super::*;
use std::sync::mpsc::{channel, Receiver};

struct Segment {
    offset: usize,
    row: usize,
    stride: usize,
    rows: usize,
}
pub(in crate::canvas_wgpu::scene::gpu_tests) struct Readback {
    buffer: wgpu::Buffer,
    segments: Vec<Segment>,
    ready: Receiver<Result<(), wgpu::BufferAsyncError>>,
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn wait(device: &wgpu::Device) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
}
fn encode(
    texture: &wgpu::Texture,
    levels: std::ops::Range<u32>,
    encoder: &mut wgpu::CommandEncoder,
    device: &wgpu::Device,
) -> Readback {
    let mut segments = Vec::new();
    let mut bytes = 0usize;
    for mip in levels.clone() {
        let row = (texture.width() >> mip).max(1) as usize * 8;
        let stride = row.div_ceil(256) * 256;
        let rows =
            (texture.height() >> mip).max(1) as usize * texture.depth_or_array_layers() as usize;
        segments.push(Segment {
            offset: bytes,
            row,
            stride,
            rows,
        });
        bytes += stride * rows;
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Charlie实际Cube/LUT回读"),
        size: bytes as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (mip, segment) in levels.zip(&segments) {
        let width = (texture.width() >> mip).max(1);
        let height = (texture.height() >> mip).max(1);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: segment.offset as u64,
                    bytes_per_row: Some(segment.stride as u32),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: texture.depth_or_array_layers(),
            },
        );
    }
    let (tx, ready) = channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |r| {
        tx.send(r).unwrap()
    });
    Readback {
        buffer,
        segments,
        ready,
    }
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn encode_cube(
    texture: &wgpu::Texture,
    encoder: &mut wgpu::CommandEncoder,
    device: &wgpu::Device,
) -> Readback {
    encode(texture, 0..texture.mip_level_count(), encoder, device)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn mapped(
    readback: Readback,
    device: &wgpu::Device,
) -> Vec<u8> {
    wait(device);
    readback
        .ready
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    let mapped = readback.buffer.slice(..).get_mapped_range();
    let mut raw = Vec::new();
    for segment in readback.segments {
        for row in 0..segment.rows {
            let start = segment.offset + row * segment.stride;
            raw.extend_from_slice(&mapped[start..start + segment.row]);
        }
    }
    drop(mapped);
    readback.buffer.unmap();
    raw
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn cube(
    texture: &wgpu::Texture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let mut encoder = device.create_command_encoder(&Default::default());
    let readback = encode_cube(texture, &mut encoder, device);
    queue.submit([encoder.finish()]);
    mapped(readback, device)
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn texture(
    texture: &wgpu::Texture,
    mip: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let mut encoder = device.create_command_encoder(&Default::default());
    let readback = encode(texture, mip..mip + 1, &mut encoder, device);
    queue.submit([encoder.finish()]);
    mapped(readback, device)
}
