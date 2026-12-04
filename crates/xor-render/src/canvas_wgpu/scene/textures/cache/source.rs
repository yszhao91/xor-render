//! 冷作者验证、格式选择与上传计划；不在稳定帧重新扫描payload。
mod encoding;
mod upload;
use super::{
    super::{
        TextureDeviceProfile, TexturePolicies, plan::MipUploadPlan, residency::TextureResidency,
        resident::ResidentTextureLayout,
    },
    Revision,
};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderTextureAsset, RenderTextureValidationError, TextureEncodingDecision},
};
pub(super) use upload::upload_mips;
impl Revision {
    pub(in crate::canvas_wgpu::scene::textures) fn fallback(layout: ResidentTextureLayout) -> Self {
        Self {
            value: 0,
            srgb: layout.format == wgpu::TextureFormat::Rgba8UnormSrgb,
            mip_provenance: None,
            format: layout.format,
            derived_payload_digest: None,
            extent: layout.extent,
            mip_count: layout.mip_count as usize,
            source_extent: layout.extent,
            source_mip_count: layout.mip_count as usize,
            first_source_mip: 0,
            sampling_scale: [1.0; 2],
        }
    }
}
/// 非法旧RGBA仍Remove/checker；坏派生Some和Require失败均拒绝完整事务。
pub(in crate::canvas_wgpu::scene::textures) fn select_source(
    asset: &RenderTextureAsset,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    policies: TexturePolicies,
) -> Result<Option<(Revision, ResidentTextureLayout, TextureEncodingDecision)>, CanvasRenderError> {
    if !validate_source(asset, profile, max_chunk, policies)? {
        return Ok(None);
    }
    // 尾选择只看作者链和驻留策略；压缩能力不得改变首层或取较低质量尾。
    let selected = TextureResidency::select(asset, profile.limits(), policies.residency)?;
    finish_selection(asset, profile, max_chunk, policies, selected, false)
}

/// 完整来源与Device暂存合同只验证一次；Auto的合法尾不能被过大的作者首行误删。
pub(in crate::canvas_wgpu::scene::textures) fn validate_source(
    asset: &RenderTextureAsset,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    policies: TexturePolicies,
) -> Result<bool, CanvasRenderError> {
    match asset.validate() {
        Ok(()) => {}
        Err(RenderTextureValidationError::InvalidCookedBc7(reason)) => {
            return Err(CanvasRenderError::InvalidTextureEncoding {
                texture_key: asset.key.clone(),
                reason,
            });
        }
        Err(RenderTextureValidationError::InvalidMipProvenance(reason)) => {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: asset.key.clone(),
                reason,
            });
        }
        Err(error) if asset.mip_provenance.is_some() => {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: asset.key.clone(),
                reason: error.to_string(),
            });
        }
        Err(_) => return Ok(false),
    }
    let limits = profile.limits();
    if max_chunk > limits.max_buffer_size || !max_chunk.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
    {
        if policies.encoding != crate::production::MaterialTextureEncodingPolicy::Rgba8 {
            return Err(CanvasRenderError::InvalidTextureEncoding {
                texture_key: asset.key.clone(),
                reason: "已选编码的暂存块超过实际Device限额或未满足4B对齐".into(),
            });
        }
        if asset.mip_provenance.is_some() {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: asset.key.clone(),
                reason: "显式mip来源的暂存块超过实际Device限额或未满足4B对齐".into(),
            });
        }
        return Ok(false);
    }
    Ok(true)
}

/// 原冷验证完成后，自动目录逐个选择真实合法尾，不二次哈希大型作者payload。
pub(in crate::canvas_wgpu::scene::textures) fn select_validated_at(
    asset: &RenderTextureAsset,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    policies: TexturePolicies,
    first: usize,
) -> Result<Option<(Revision, ResidentTextureLayout, TextureEncodingDecision)>, CanvasRenderError> {
    let selected = TextureResidency::at_first(asset, profile.limits(), first)?;
    finish_selection(asset, profile, max_chunk, policies, selected, true)
}
fn finish_selection(
    asset: &RenderTextureAsset,
    profile: &TextureDeviceProfile,
    max_chunk: u64,
    policies: TexturePolicies,
    selected: TextureResidency,
    skip_unuploadable: bool,
) -> Result<Option<(Revision, ResidentTextureLayout, TextureEncodingDecision)>, CanvasRenderError> {
    let limits = profile.limits();
    let (format, derived_payload_digest, decision) =
        encoding::select(asset, selected.extent, profile, policies.encoding)?;
    let blocks = crate::canvas_wgpu::uploads::TextureBlockLayout::for_format(format)
        .expect("格式选择只产生RGBA8/BC7");
    let align = u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let row_limit = max_chunk.min(u64::from(u32::MAX)) / align * align;
    if blocks
        .row_bytes(selected.extent)
        .is_none_or(|bytes| bytes > row_limit)
    {
        if skip_unuploadable {
            return Ok(None);
        }
        if policies.encoding != crate::production::MaterialTextureEncodingPolicy::Rgba8 {
            return Err(CanvasRenderError::InvalidTextureEncoding {
                texture_key: asset.key.clone(),
                reason: "已选编码的块行无法放入实际256B对齐暂存块".into(),
            });
        }
        if asset.mip_provenance.is_some() {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: asset.key.clone(),
                reason: "显式mip来源的块行无法放入实际256B对齐暂存块".into(),
            });
        }
        return Ok(None);
    }
    let layout =
        ResidentTextureLayout::new(limits, selected.extent, selected.mip_count as u32, format)?;
    Ok(Some((
        Revision {
            value: asset.revision,
            srgb: asset.srgb,
            mip_provenance: asset.mip_provenance,
            format,
            derived_payload_digest,
            extent: selected.extent,
            mip_count: selected.mip_count,
            source_extent: selected.source_extent,
            source_mip_count: selected.source_mip_count,
            first_source_mip: selected.first_source_mip,
            sampling_scale: selected.sampling_scale,
        },
        layout,
        decision,
    )))
}
