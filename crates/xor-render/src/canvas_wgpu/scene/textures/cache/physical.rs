//! 物理身份仅取实际上传的完整内容及选中尾布局；逻辑资产身份和采样修订保持独立。
use super::super::GpuTexture;
use super::Revision;
use crate::production::RenderTextureAsset;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene::textures) struct ColdPhysicalIdentity {
    digest: [u8; 32],
    format: wgpu::TextureFormat,
    extent: [u32; 2],
    mip_count: usize,
    source_extent: [u32; 2],
    source_mip_count: usize,
    first_source_mip: u32,
    sampling_scale: [u32; 2],
}

impl ColdPhysicalIdentity {
    /// 调用前必须逐逻辑来源完成Some、格式和mip布局验证；哈希不替代这些准入。
    pub(super) fn capture(asset: &RenderTextureAsset, revision: Revision) -> Self {
        let mut hash = Sha256::new();
        hash.update(b"xor-gpu-texture-physical/1");
        for level in 0..revision.mip_count {
            let source_level = revision.first_source_mip as usize + level;
            let bytes = if revision.derived_payload_digest.is_some() {
                &asset.cooked_bc7.as_ref().expect("BC7来源已严格验证").mips[source_level].blocks[..]
            } else {
                &asset.mips[source_level].rgba8[..]
            };
            let extent = revision.extent.map(|v| (v >> level).max(1));
            hash.update((level as u64).to_le_bytes());
            for axis in extent {
                hash.update(axis.to_le_bytes());
            }
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        }
        Self {
            digest: hash.finalize().into(),
            format: revision.format,
            extent: revision.extent,
            mip_count: revision.mip_count,
            source_extent: revision.source_extent,
            source_mip_count: revision.source_mip_count,
            first_source_mip: revision.first_source_mip,
            sampling_scale: revision.sampling_scale.map(f32::to_bits),
        }
    }
}

/// 冷计划持有现有资源的收费凭证，或引用本批先前的唯一上传根；不是资源注册表。
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::textures) enum PhysicalSource {
    Ready { texture: Box<GpuTexture> },
    Planned(String),
}
