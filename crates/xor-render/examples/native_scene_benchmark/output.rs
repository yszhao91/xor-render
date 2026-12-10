//! 与网页相同的sRGB中间目标及末尾blit；PNG只在测量结束后回读，不计入热帧。
use std::{path::Path, sync::mpsc, time::Duration};
use xor_gpu::GpuContext;
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

pub(crate) struct Output {
    pub color: wgpu::TextureView,
    pub presented: wgpu::TextureView,
    texture: wgpu::Texture,
    pub blit: xor_gpu::GpuTextureBlit,
    width: u32,
    height: u32,
}

impl Output {
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let create = |label, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage,
                view_formats: &[],
            })
        };
        let source = create(
            "原生九灯同网页中间目标",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let texture = create(
            "原生九灯离屏呈现目标",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        Self {
            color: source.create_view(&Default::default()),
            presented: texture.create_view(&Default::default()),
            texture,
            blit: xor_gpu::GpuTextureBlit::new(device, FORMAT),
            width,
            height,
        }
    }

    pub fn capture(&self, context: &std::sync::Arc<GpuContext>, path: &Path) -> Result<(), String> {
        let row = (self.width * 4).div_ceil(256) * 256;
        let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("原生九灯验收回读"),
            size: u64::from(row) * u64::from(self.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut frame = context.create_frame_encoder(Some("测量外PNG回读"));
        frame.encoder_mut().copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(self.height),
                },
            },
            self.texture.size(),
        );
        context
            .submit_frame(frame.finish())
            .map_err(|e| e.to_string())?;
        let (send, receive) = mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        wait(context.device())?;
        receive
            .recv_timeout(Duration::from_secs(15))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mapped = buffer.slice(..).get_mapped_range();
        let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
        for line in mapped.chunks_exact(row as usize) {
            for p in line[..(self.width * 4) as usize].as_chunks::<4>().0 {
                rgba.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        drop(mapped);
        buffer.unmap();
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        let mut png = png::Encoder::new(file, self.width, self.height);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()
            .map_err(|e| e.to_string())?
            .write_image_data(&rgba)
            .map_err(|e| e.to_string())
    }
}

pub(crate) fn wait(device: &wgpu::Device) -> Result<(), String> {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(15)),
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}
