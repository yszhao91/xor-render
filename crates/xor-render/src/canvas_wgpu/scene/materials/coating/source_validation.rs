//! 新涂层三槽必须是真实线性角色；原base的None provenance/checker合同不变。
use super::super::{MaterialGpuCache, TextureQualityView};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{MaterialGraphTextureFormat, RenderMaterialTextures},
};
pub(in crate::canvas_wgpu::scene::materials) fn validate(
    textures: &RenderMaterialTextures,
    cache: Option<&MaterialGpuCache>,
    future: Option<TextureQualityView<'_>>,
) -> Result<(), CanvasRenderError> {
    let Some(coat) = &textures.clearcoat else {
        return Ok(());
    };
    let directory = future
        .map(|v| v.textures)
        .or_else(|| cache.map(|c| c.textures.residency_directory().as_ref()))
        .unwrap_or_default();
    for key in coat.dependencies() {
        let slot = directory.binary_search_by(|t| t.key.as_str().cmp(key));
        let texture = slot.ok().map(|i| &directory[i]);
        let valid = texture.is_some_and(|t| {
            matches!(
                t.format,
                MaterialGraphTextureFormat::Rgba8Unorm | MaterialGraphTextureFormat::Bc7RgbaUnorm
            )
        });
        if !valid {
            return Err(CanvasRenderError::InvalidTextureMipProvenance{texture_key:key.into(),reason:"涂层槽必须引用同版目录中的实际线性Data/Normal角色，不能用srgb primary或缺失checker".into()});
        }
    }
    Ok(())
}
