//! 回读最终sRGB附件并无损封装；不改颜色、曝光或生产Texture权限。
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    path::Path,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

pub(super) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub(super) struct Output {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    extent: [u32; 2],
}

pub(super) struct Readback {
    buffer: wgpu::Buffer,
    completion: Receiver<Result<(), wgpu::BufferAsyncError>>,
    row: usize,
    stride: usize,
    height: usize,
}

impl Output {
    pub(super) fn new(device: &wgpu::Device, extent: [u32; 2]) -> Result<Self, String> {
        let limits = device.limits();
        if extent.contains(&0) || extent.iter().any(|n| *n > limits.max_texture_dimension_2d) {
            return Err("出图尺寸必须非零且不超过实际Device纹理限制".into());
        }
        let bytes = u64::from(extent[0])
            .checked_mul(4)
            .and_then(|row| row.checked_add(255))
            .map(|row| row / 256 * 256)
            .and_then(|stride| stride.checked_mul(u64::from(extent[1])))
            .ok_or("图片回读字节溢出")?;
        if bytes > limits.max_buffer_size || usize::try_from(bytes).is_err() {
            return Err("图片回读容量超过实际Device或宿主地址限制".into());
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("PBR展示最终sRGB输出"),
            size: wgpu::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Ok(Self {
            texture,
            view,
            extent,
        })
    }

    pub(super) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// 与生产帧共用encoder；map仅在宿主真正提交后执行。
    pub(super) fn encode_readback(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Readback {
        let row = self.extent[0] * 4;
        let stride = row.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("PBR展示最终附件回读"),
            size: u64::from(stride) * u64::from(self.extent[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(self.extent[1]),
                },
            },
            self.texture.size(),
        );
        let (sender, completion) = mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        Readback {
            buffer,
            completion,
            row: row as usize,
            stride: stride as usize,
            height: self.extent[1] as usize,
        }
    }
}

impl Readback {
    /// 显式等待仅用于一次离屏出图宿主；不进入引擎实时帧热路径。
    pub(super) fn pixels(self, device: &wgpu::Device) -> Result<Vec<u8>, String> {
        wait(device)?;
        self.completion
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("图片映射回调未完成：{e}"))?
            .map_err(|e| format!("图片映射失败：{e}"))?;
        let mapped = self.buffer.get_mapped_range(..);
        let pixels = mapped
            .chunks_exact(self.stride)
            .take(self.height)
            .flat_map(|row| row[..self.row].iter().copied())
            .collect();
        drop(mapped);
        self.buffer.unmap();
        Ok(pixels)
    }
}

pub(super) fn wait(device: &wgpu::Device) -> Result<(), String> {
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(60)),
        })
        .map(|_| ())
        .map_err(|e| format!("等待实际GPU提交完成失败：{e}"))
}

pub(super) fn save(
    directory: &Path,
    label: &str,
    extent: [u32; 2],
    pixels: &[u8],
    facts: &Value,
) -> Result<Value, String> {
    let raw = directory.join(format!("{label}.rgba"));
    let png = directory.join(format!("{label}.png"));
    let metadata = directory.join(format!("{label}.json"));
    let expected = u64::from(extent[0]) * u64::from(extent[1]) * 4;
    if u64::try_from(pixels.len()).map_err(|e| e.to_string())? != expected {
        return Err("紧凑RGBA长度与实际附件尺寸不一致".into());
    }
    write_new(&raw, pixels)?;
    let file = File::options()
        .write(true)
        .create_new(true)
        .open(&png)
        .map_err(|e| format!("创建PNG失败 {}：{e}", png.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), extent[0], extent[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // 附件已经是sRGB字节；sRGB chunk只描述颜色空间，不转换样本。
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(pixels).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    let record = json!({
        "label":label,"extent":extent,"rgba_path":raw,"png_path":png,
        "rgba_bytes":pixels.len(),"rgba_sha256":format!("{:x}", Sha256::digest(pixels)),
        "encoding":"lossless RGBA8; sRGB chunk; no color conversion or image adjustment",
        "facts":facts,
    });
    write_new(
        &metadata,
        &serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?,
    )?;
    Ok(record)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(bytes))
        .map_err(|e| format!("写入出图证据失败 {}：{e}", path.display()))
}
