//! 同源配对和GPU flags是明确映射；不复制资产flags bits或重复摘要格式。
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{RenderAssetSnapshot, RenderNormalMomentAsset},
};
use std::collections::HashMap;
pub(in crate::canvas_wgpu::scene::textures) fn validate_sources(
    assets: &RenderAssetSnapshot,
) -> Result<HashMap<&str, &RenderNormalMomentAsset>, CanvasRenderError> {
    let authors = assets
        .textures
        .iter()
        .map(|t| (t.key.as_str(), t))
        .collect::<HashMap<_, _>>();
    let mut sources = HashMap::new();
    sources
        .try_reserve(assets.normal_statistics.len())
        .map_err(|_| CanvasRenderError::TextureResourceCapacityOverflow)?;
    for source in &assets.normal_statistics {
        let invalid = |reason: String| CanvasRenderError::InvalidTextureEncoding {
            texture_key: source.texture_key.clone(),
            reason,
        };
        if source.texture_key.is_empty()
            || sources
                .insert(source.texture_key.as_str(), source)
                .is_some()
        {
            return Err(invalid("法线统计配对key为空或重复".into()));
        }
        let author = authors
            .get(source.texture_key.as_str())
            .ok_or_else(|| invalid("法线统计找不到作者纹理".into()))?;
        if author.revision != source.texture_revision {
            return Err(invalid("法线统计与作者修订不匹配".into()));
        }
        source
            .chain
            .validate_against_author(
                author.srgb,
                author.mip_provenance,
                author
                    .mips
                    .iter()
                    .map(|m| (m.width, m.height, m.rgba8.as_ref())),
            )
            .map_err(|e| invalid(format!("法线统计侧载无效：{e}")))?;
    }
    Ok(sources)
}
pub(in crate::canvas_wgpu::scene::textures) fn gpu_flags(
    chain: &xor_asset::NormalMomentChain,
) -> u32 {
    let flags = chain.provenance.flags;
    1 | (u32::from(flags.whole_source_positive_z()) << 1)
        | (u32::from(flags.whole_source_negative_z()) << 2)
        | (u32::from(flags.constant_direction()) << 3)
}
