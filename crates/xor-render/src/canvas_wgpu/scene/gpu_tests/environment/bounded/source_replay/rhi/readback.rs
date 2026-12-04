//! 小Buffer设备仍回读整张实际源：每条带不超过actual limit，一次真实submit。
use super::*;

pub(super) fn source_rows(
    binding: &EnvironmentTextureBinding,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let width = binding.texture.width();
    let height = binding.texture.height();
    let row_bytes = u64::from(width).checked_mul(8).unwrap();
    let stride = row_bytes.div_ceil(256) * 256;
    let rows_per_buffer = (device.limits().max_buffer_size / stride).min(u64::from(height));
    assert!(rows_per_buffer > 0, "实际设备至少能放一行读回");
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pending = Vec::new();
    let mut origin_y = 0;
    while origin_y < height {
        let rows = (height - origin_y).min(rows_per_buffer as u32);
        let size = stride * u64::from(rows);
        assert!(size <= device.limits().max_buffer_size);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("E39小Buffer实际全源条带读回"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &binding.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: origin_y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride as u32),
                    rows_per_image: Some(rows),
                },
            },
            wgpu::Extent3d {
                width,
                height: rows,
                depth_or_array_layers: 1,
            },
        );
        let (sender, receiver) = std::sync::mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            sender.send(result).unwrap();
        });
        pending.push((buffer, receiver, origin_y, rows));
        origin_y += rows;
    }
    queue.submit([encoder.finish()]);
    support::frame::wait(device);
    let mut output = vec![0; (row_bytes * u64::from(height)) as usize];
    for (buffer, receiver, origin, rows) in pending {
        receiver
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap();
        {
            let data = buffer.slice(..).get_mapped_range();
            for local in 0..rows {
                let source = (u64::from(local) * stride) as usize;
                let target = (u64::from(origin + local) * row_bytes) as usize;
                output[target..target + row_bytes as usize]
                    .copy_from_slice(&data[source..source + row_bytes as usize]);
            }
        }
        buffer.unmap();
    }
    output
}
