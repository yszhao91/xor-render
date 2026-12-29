//! 实际Copy参数随日志封存；physical texel行和buffer块行明确分开。
use super::*;

pub(super) enum TextureSource {
    Staging(wgpu::Buffer),
    Resident(wgpu::Texture),
}

pub(super) struct TextureCopy {
    pub(super) source: TextureSource,
    pub(super) target: wgpu::Texture,
    pub(super) offset: u64,
    pub(super) mip: u32,
    // 环境receipt沿用texel行；BC第一块行乘4后才记此字段。
    pub(super) first_row: u32,
    pub(super) width: u32,
    pub(super) rows: u32,
    pub(super) buffer_rows: u32,
    pub(super) stride: u32,
    pub(super) bytes: u64,
    pub(super) receipt: Option<CopyFragmentReceipt>,
    // 仅自动候选Copy设置；同原账本凭证，不另分配或重复收费。
    pub(super) target_lease: Option<ResourceLease>,
}
impl TextureCopy {
    pub(super) fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        let source = match &self.source {
            TextureSource::Staging(buffer) => buffer,
            TextureSource::Resident(old) => {
                let origin = wgpu::Origin3d {
                    x: 0,
                    y: self.first_row,
                    z: 0,
                };
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..old.as_image_copy()
                    },
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..self.target.as_image_copy()
                    },
                    wgpu::Extent3d {
                        width: self.width,
                        height: self.rows,
                        depth_or_array_layers: 1,
                    },
                );
                return;
            }
        };
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: source,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: self.offset,
                    bytes_per_row: Some(self.stride),
                    rows_per_image: Some(self.buffer_rows),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: self.mip,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: self.first_row,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.rows,
                depth_or_array_layers: 1,
            },
        );
    }
}
