//! 真实纹理每mip提交回读；按实际maxBufferSize分行条带，不只验证CPU金字塔模型。
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn wait(device: &wgpu::Device) {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    mip: u32,
    extent: [u32; 2],
) -> Vec<u32> {
    let [width, height] = extent;
    let row = width * 4;
    let stride = row.div_ceil(256) * 256;
    let max_rows =
        (device.limits().max_buffer_size / u64::from(stride)).min(u64::from(height)) as u32;
    assert!(
        max_rows > 0,
        "readback一行需独立Device准入，不能绕过实际buffer上限"
    );
    if texture.format() == wgpu::TextureFormat::Depth32Float {
        assert_eq!(
            max_rows, height,
            "Depth复制必须完整subresource；大图需另用真实load probe到R32再条带回读"
        );
    }
    let mut result = Vec::with_capacity((width * height) as usize);
    for origin in (0..height).step_by(max_rows as usize) {
        let rows = (height - origin).min(max_rows);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("M1实际mip回读条带"),
            size: u64::from(stride) * u64::from(rows),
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
                    y: origin,
                    z: 0,
                },
                aspect: if texture.format() == wgpu::TextureFormat::Depth32Float {
                    wgpu::TextureAspect::DepthOnly
                } else {
                    wgpu::TextureAspect::All
                },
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
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |r| {
            tx.send(r).unwrap();
        });
        queue.submit([encoder.finish()]);
        wait(device);
        rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
        {
            let mapped = buffer.slice(..).get_mapped_range();
            for row in mapped.chunks_exact(stride as usize) {
                result.extend(
                    row[..width as usize * 4]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| u32::from_le_bytes(*b)),
                );
            }
        }
        buffer.unmap();
    }
    result
}
