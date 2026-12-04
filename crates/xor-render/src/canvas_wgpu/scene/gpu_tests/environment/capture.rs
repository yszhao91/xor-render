//! 实际生产纹理的每面/每 mip 回读；调用者必须持 Texture+原票据配对 observer。
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;

mod fragment_inputs;
mod half;
mod probe;
pub(super) use fragment_inputs::{fragment_inputs, FragmentInputs};
pub(super) use half::{decode, half_ulp};
pub(super) use probe::cube_samples;

#[derive(Clone)]
pub(super) struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f64; 4]>,
}

pub(super) struct CubeMip {
    pub size: u32,
    pub faces: [Image; 6],
}

impl CubeMip {
    pub fn energy(&self) -> [f64; 3] {
        let mut result = [0.0; 3];
        for face in &self.faces {
            for y in 0..self.size {
                for x in 0..self.size {
                    let p = face.pixels[(y * self.size + x) as usize];
                    let omega = oracle::cube_omega(x, y, self.size);
                    for i in 0..3 {
                        result[i] += p[i] * omega;
                    }
                }
            }
        }
        result
    }
}

pub(super) fn cube(
    texture: &EnvironmentTextureBinding,
    mip: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> CubeMip {
    let size = (texture.texture.width() >> mip).max(1);
    CubeMip {
        size,
        faces: std::array::from_fn(|face| {
            read(
                texture,
                mip,
                face as u32,
                device,
                queue,
                &format!("{label}-mip{mip}-face{face}"),
            )
        }),
    }
}

pub(super) fn read(
    binding: &EnvironmentTextureBinding,
    mip: u32,
    layer: u32,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> Image {
    let texture = &binding.texture;
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba16Float);
    let width = (texture.width() >> mip).max(1);
    let height = (texture.height() >> mip).max(1);
    let stride = (width * 8).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("环境实际面/mip独立回读"),
        size: u64::from(stride) * u64::from(height),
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
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        tx.send(result).unwrap()
    });
    queue.submit([encoder.finish()]);
    super::super::target_budget::support::wait(device);
    rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    let bytes: Vec<u8> = buffer
        .slice(..)
        .get_mapped_range()
        .chunks_exact(stride as usize)
        .flat_map(|row| row[..width as usize * 8].iter().copied())
        .collect();
    buffer.unmap();
    super::super::image::save(label, "rgba16f", &bytes);
    Image {
        width,
        height,
        pixels: decode(&bytes),
    }
}
