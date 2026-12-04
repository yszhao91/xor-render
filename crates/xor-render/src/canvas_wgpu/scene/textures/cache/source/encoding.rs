//! 真实Device授权、已配对派生链和已选尾共同决定格式；不做热转码。
use super::*;
use crate::production::{
    MaterialTextureEncodingPolicy as Policy, TextureEncodingFallbackReason as Reason,
};

pub(super) fn select(
    asset: &RenderTextureAsset,
    extent: [u32; 2],
    profile: &TextureDeviceProfile,
    policy: Policy,
) -> Result<
    (
        wgpu::TextureFormat,
        Option<[u8; 32]>,
        TextureEncodingDecision,
    ),
    CanvasRenderError,
> {
    let fallback = if policy == Policy::Rgba8 {
        None
    } else if !profile.bc7_enabled() {
        Some(Reason::DeviceBcUnavailable)
    } else if asset.cooked_bc7.is_none() {
        Some(Reason::CookedBc7Missing)
    } else if extent.iter().any(|axis| !axis.is_multiple_of(4)) {
        Some(Reason::UnalignedTailBase)
    } else {
        None
    };
    if policy == Policy::RequireBc7 {
        if let Some(reason) = fallback {
            return Err(CanvasRenderError::InvalidTextureEncoding {
                texture_key: asset.key.clone(),
                reason: format!("RequireBc7的已选作者尾不可用：{reason:?}"),
            });
        }
    }
    let bc7 = policy != Policy::Rgba8 && fallback.is_none();
    let format = match (bc7, asset.srgb) {
        (false, false) => wgpu::TextureFormat::Rgba8Unorm,
        (false, true) => wgpu::TextureFormat::Rgba8UnormSrgb,
        (true, false) => wgpu::TextureFormat::Bc7RgbaUnorm,
        (true, true) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
    };
    let digest = bc7.then(|| {
        asset
            .cooked_bc7
            .as_ref()
            .expect("已验证完整BC7链")
            .encoded_payload_digest
    });
    Ok((
        format,
        digest,
        TextureEncodingDecision {
            key: asset.key.clone(),
            actual_format: super::super::super::directory::graph_format(format),
            fallback,
        },
    ))
}
