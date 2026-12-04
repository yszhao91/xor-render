//! 实际RGBA32F投影纹理逐层回读；负方向合法，不能套用half/HDR非负解码。
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;

pub(super) fn read(
    binding: &EnvironmentTextureBinding,
    layer: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> Vec<[f64; 4]> {
    let texture = &binding.texture;
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba32Float);
    assert_eq!(texture.mip_level_count(), 1);
    assert_eq!(
        texture.size(),
        wgpu::Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 6,
        }
    );
    assert_eq!(binding.lease.bytes(), 32 * 32 * 6 * 16);
    let stride = 32 * 16;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("环境RGBA32F投影实际层回读"),
        size: u64::from(stride) * 32,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(32),
            },
        },
        wgpu::Extent3d {
            width: 32,
            height: 32,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap();
    });
    queue.submit([encoder.finish()]);
    support::frame::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range().to_vec();
    buffer.unmap();
    super::super::image::save(label, "rgba32f", &bytes);
    bytes
        .as_chunks::<16>()
        .0
        .iter()
        .map(|pixel| {
            std::array::from_fn(|axis| {
                let start = axis * 4;
                let value = f32::from_le_bytes(pixel[start..start + 4].try_into().unwrap());
                assert!(value.is_finite(), "{label} 非有限RGBA32F分量：{value}");
                f64::from(value)
            })
        })
        .collect()
}
