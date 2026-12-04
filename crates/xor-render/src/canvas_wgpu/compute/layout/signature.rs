//! 版本化typed布局摘要；不对Debug文本或作者数据值取hash。
use super::*;
use sha2::{Digest, Sha256};
pub(super) fn hash(bindings: &[BindingLayout]) -> Result<[u8; 32], E> {
    let mut h = Sha256::new();
    h.update(b"xor-shader-layout/2");
    h.update((bindings.len() as u32).to_le_bytes());
    for b in bindings {
        h.update(b.group.to_le_bytes());
        h.update(b.binding.to_le_bytes());
        h.update(b.visibility.bits().to_le_bytes());
        match b.ty.ok_or_else(|| E::Invalid("BGL尚未绑定".into()))? {
            wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset,
                min_binding_size,
            } => {
                h.update([
                    0,
                    match ty {
                        wgpu::BufferBindingType::Uniform => 0,
                        wgpu::BufferBindingType::Storage { read_only: true } => 1,
                        wgpu::BufferBindingType::Storage { read_only: false } => 2,
                    },
                    u8::from(has_dynamic_offset),
                ]);
                h.update(min_binding_size.map_or(0, |n| n.get()).to_le_bytes());
            }
            wgpu::BindingType::Sampler(s) => h.update([
                1,
                match s {
                    wgpu::SamplerBindingType::Filtering => 0,
                    wgpu::SamplerBindingType::NonFiltering => 1,
                    wgpu::SamplerBindingType::Comparison => 2,
                },
            ]),
            wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled,
            } => h.update([
                2,
                match sample_type {
                    wgpu::TextureSampleType::Float { filterable: false } => 0,
                    wgpu::TextureSampleType::Float { filterable: true } => 1,
                    wgpu::TextureSampleType::Sint => 2,
                    wgpu::TextureSampleType::Uint => 3,
                    wgpu::TextureSampleType::Depth => 4,
                },
                dim(view_dimension),
                u8::from(multisampled),
            ]),
            wgpu::BindingType::StorageTexture {
                access,
                format,
                view_dimension,
            } => {
                h.update([
                    3,
                    match access {
                        wgpu::StorageTextureAccess::WriteOnly => 0,
                        wgpu::StorageTextureAccess::ReadOnly => 1,
                        wgpu::StorageTextureAccess::ReadWrite => 2,
                        wgpu::StorageTextureAccess::Atomic => 3,
                    },
                    dim(view_dimension),
                ]);
                let Kind::Texture {
                    class:
                        xor_xsl::shader_module::ShaderTextureClass::Storage {
                            naga29_format: name,
                            ..
                        },
                    ..
                } = &b.kind
                else {
                    return Err(E::Invalid("Storage布局丢失原格式身份".into()));
                };
                let _ = format;
                h.update((name.len() as u32).to_le_bytes());
                h.update(name.as_bytes());
            }
            _ => return Err(E::Unsupported("非本Host资源布局".into())),
        }
    }
    Ok(h.finalize().into())
}
fn dim(d: wgpu::TextureViewDimension) -> u8 {
    match d {
        wgpu::TextureViewDimension::D1 => 0,
        wgpu::TextureViewDimension::D2 => 1,
        wgpu::TextureViewDimension::D2Array => 2,
        wgpu::TextureViewDimension::Cube => 3,
        wgpu::TextureViewDimension::CubeArray => 4,
        wgpu::TextureViewDimension::D3 => 5,
    }
}
