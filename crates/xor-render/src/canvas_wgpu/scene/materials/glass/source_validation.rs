//! 线性Data角色与同次未来实际目录相符；全部声明包括零factor均严格验证。
use super::super::{MaterialGpuCache, TextureQualityView};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{MaterialGraphTextureFormat as F, RenderMaterialTextures},
};
pub(in crate::canvas_wgpu::scene::materials) fn validate(
    t: &RenderMaterialTextures,
    cache: Option<&MaterialGpuCache>,
    future: Option<TextureQualityView<'_>>,
) -> Result<(), CanvasRenderError> {
    let directory = future
        .map(|v| v.textures)
        .or_else(|| cache.map(|c| c.textures.residency_directory().as_ref()))
        .unwrap_or_default();
    for key in t
        .transmission
        .as_ref()
        .into_iter()
        .flat_map(|v| v.dependencies())
        .chain(t.volume.as_ref().into_iter().flat_map(|v| v.dependencies()))
    {
        if !directory
            .binary_search_by(|v| v.key.as_str().cmp(key))
            .ok()
            .map(|i| &directory[i])
            .is_some_and(|t| matches!(t.format, F::Rgba8Unorm | F::Bc7RgbaUnorm))
        {
            return Err(CanvasRenderError::InvalidTextureMipProvenance {
                texture_key: key.into(),
                reason: "玻璃透射/厚度须存在于同版线性Data目录".into(),
            });
        }
    }
    Ok(())
}
