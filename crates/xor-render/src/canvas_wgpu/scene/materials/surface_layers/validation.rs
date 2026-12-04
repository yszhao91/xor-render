//! 明确的LinearData A/sRGB RGB角色，缺键不得回checker并伪成功。
use super::super::{MaterialGpuCache, TextureQualityView};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{MaterialGraphTextureFormat as F, RenderMaterialTextures},
};
pub(in crate::canvas_wgpu::scene::materials) fn validate(
    textures: &RenderMaterialTextures,
    cache: Option<&MaterialGpuCache>,
    future: Option<TextureQualityView<'_>>,
) -> Result<(), CanvasRenderError> {
    let a = textures.anisotropy.as_ref();
    let s = textures.sheen.as_ref();
    let directory = future
        .map(|v| v.textures)
        .or_else(|| cache.map(|c| c.textures.residency_directory().as_ref()))
        .unwrap_or_default();
    for (name, srgb) in [
        (a.and_then(|v| v.texture.as_deref()), false),
        (s.and_then(|v| v.color.as_deref()), true),
        (s.and_then(|v| v.roughness.as_deref()), false),
    ] {
        let Some(key) = name else { continue };
        let entry = directory
            .binary_search_by(|t| t.key.as_str().cmp(key))
            .ok()
            .map(|i| &directory[i]);
        let valid = entry.is_some_and(|t| {
            if srgb {
                matches!(t.format, F::Rgba8UnormSrgb | F::Bc7RgbaUnormSrgb)
            } else {
                matches!(t.format, F::Rgba8Unorm | F::Bc7RgbaUnorm)
            }
        });
        if !valid {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: key.into(),
                reason: "各向异性/Sheen粗糙度必须为实际线性Data，Sheen颜色必须为实际sRGB颜色，均须存在于同版目录"
                    .into(),
            });
        }
    }
    Ok(())
}
