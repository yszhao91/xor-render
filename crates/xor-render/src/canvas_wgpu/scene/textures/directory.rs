//! 当前/未来实际尾描述的冷目录；未来项不伪造尚未创建的GPU分配身份。
use super::cache::Revision;

/// CPU缓存和帧图共享同一语义描述；bank另有固定四分配合同。
pub(in crate::canvas_wgpu) type TextureResidencyDescriptor =
    crate::production::MaterialGraphTexture;

pub(super) fn descriptor(key: &str, revision: Revision) -> TextureResidencyDescriptor {
    TextureResidencyDescriptor {
        key: key.to_owned(),
        source_revision: revision.value,
        first_source_mip: revision.first_source_mip,
        extent: revision.extent,
        mip_count: revision.mip_count as u32,
        format: graph_format(revision.format),
        derived_payload_digest: revision.derived_payload_digest,
    }
}

pub(in crate::canvas_wgpu::scene::textures) fn graph_format(
    format: wgpu::TextureFormat,
) -> crate::production::MaterialGraphTextureFormat {
    use crate::production::MaterialGraphTextureFormat as F;
    match format {
        wgpu::TextureFormat::Rgba16Float => F::Rgba16Float,
        wgpu::TextureFormat::Rgba8Unorm => F::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb => F::Rgba8UnormSrgb,
        wgpu::TextureFormat::Bc7RgbaUnorm => F::Bc7RgbaUnorm,
        wgpu::TextureFormat::Bc7RgbaUnormSrgb => F::Bc7RgbaUnormSrgb,
        _ => unreachable!("材质实际格式已在冷选择中验证"),
    }
}
