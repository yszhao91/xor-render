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

/// 已提交 RGBA 尾的不可变分配。弱引用阻止旧地址被复用，写时复制会使对应层失配。
/// 每次冷提交都按最终逻辑来源换代。不能用键、版本号或未受保护的裸地址作证明。
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::textures) struct MipSources(
    std::sync::Arc<[std::sync::Weak<[u8]>]>,
);

impl MipSources {
    pub(super) fn bind(asset: &RenderTextureAsset, revision: Revision) -> Option<Self> {
        if revision.derived_payload_digest.is_some() {
            return None;
        }
        let levels = asset.mips.get(revision.first_source_mip as usize..)?;
        (levels.len() == revision.mip_count).then(|| {
            Self(
                levels
                    .iter()
                    .map(|m| std::sync::Arc::downgrade(&m.rgba8))
                    .collect(),
            )
        })
    }

    pub(super) fn matches(&self, asset: &RenderTextureAsset, revision: Revision) -> bool {
        let Some(levels) = asset.mips.get(revision.first_source_mip as usize..) else {
            return false;
        };
        revision.derived_payload_digest.is_none()
            && levels.len() == revision.mip_count
            && self.0.len() == levels.len()
            && self.0.iter().zip(levels).all(|(old, mip)| {
                old.upgrade()
                    .is_some_and(|source| std::sync::Arc::ptr_eq(&source, &mip.rgba8))
            })
    }
}

/// 此前已按完整内容验证过同一个上传尾。所有逻辑来源校验仍先于这一步。
pub(super) fn identity(
    asset: &RenderTextureAsset,
    revision: Revision,
    mode: super::TexturePlanMode,
    current: Option<&GpuTexture>,
) -> ColdPhysicalIdentity {
    current
        .filter(|old| mode == super::TexturePlanMode::Normal && old.revision == revision)
        .filter(|old| {
            old.mip_sources
                .as_ref()
                .is_some_and(|s| s.matches(asset, revision))
        })
        .and_then(|old| old.physical.clone())
        .unwrap_or_else(|| ColdPhysicalIdentity::capture(asset, revision))
}
