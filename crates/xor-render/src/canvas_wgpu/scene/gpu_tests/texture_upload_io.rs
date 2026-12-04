//! 任意奇数尺寸/mip的独立回读，只在专项测试中阻塞等待完成。
use super::*;
pub(super) fn read_buffer(
    source: &wgpu::Buffer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("independent buffer tail reference"),
        size: 12,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(source, 0, &target, 0, 12);
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&target, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let result = target.slice(..).get_mapped_range().to_vec();
    target.unmap();
    result
}
pub(super) fn read_mip(
    texture: &wgpu::Texture,
    level: u32,
    extent: [u32; 2],
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let [width, height] = extent;
    let stride = (width * 4).div_ceil(256) * 256;
    // 请求的device单Buffer上限64KiB，回读也分行批次，不能绕过其限制。
    let rows_per_buffer = (device.limits().max_buffer_size / u64::from(stride)) as u32;
    let mut result = Vec::with_capacity((width * height * 4) as usize);
    let mut row = 0;
    while row < height {
        let rows = rows_per_buffer.min(height - row);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("independent odd mip readback"),
            size: u64::from(stride * rows),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: wgpu::Origin3d { x: 0, y: row, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(rows),
                },
            },
            wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
        let (tx, rx) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |value| {
            tx.send(value).unwrap();
        });
        queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        {
            let mapped = buffer.slice(..).get_mapped_range();
            for source in mapped.chunks_exact(stride as usize) {
                result.extend_from_slice(&source[..(width * 4) as usize]);
            }
        }
        buffer.unmap();
        row += rows;
    }
    result
}
