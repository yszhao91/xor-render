//! 原模型producer切换真实基础颜色用途；不改glTF或其它槽。
use super::super::*;
pub(in crate::importers::model_importer) fn apply(
    materials: &mut [MaterialData],
    settings: &ModelImportSettings,
) -> XorResult<()> {
    if settings.mask_coverage == crate::MaterialMaskCoverage::HardCutoff {
        return Ok(());
    }
    for material in materials
        .iter_mut()
        .filter(|m| m.alpha_mode == crate::MaterialAlphaMode::Mask)
    {
        let reference = material
            .base_color_texture
            .as_mut()
            .ok_or_else(|| XorError::message("面积AlphaHash需要真实基础颜色图片"))?;
        if reference.uv_transform.tex_coord != 0 {
            return Err(XorError::message("面积AlphaHash首批只支持UV0"));
        }
        reference.recipe = crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::mask_area_probability(
                material.alpha_cutoff,
                material.base_color_factor[3],
            )?,
        };
    }
    Ok(())
}
