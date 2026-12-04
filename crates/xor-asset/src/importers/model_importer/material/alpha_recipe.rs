//! MASK用途绑定真实阈值和因子；同图片的普通颜色/不同裁剪不能共用另一用途。
use super::*;

pub(in crate::importers::model_importer) fn is_coverage(recipe: Recipe) -> bool {
    matches!(
        recipe,
        Recipe::Color {
            alpha: TextureAlphaFilter::CutoffCoverage { .. }
                | TextureAlphaFilter::MaskAreaProbability { .. }
        }
    )
}

pub(super) fn base_color_recipe(material: &gltf::Material<'_>) -> XorResult<Recipe> {
    let alpha = if material.alpha_mode() == gltf::material::AlphaMode::Mask {
        TextureAlphaFilter::cutoff_coverage(
            material.alpha_cutoff().unwrap_or(0.5),
            material.pbr_metallic_roughness().base_color_factor()[3],
        )?
    } else {
        TextureAlphaFilter::Independent
    };
    Ok(Recipe::Color { alpha })
}

pub(super) fn validate_material(material: &MaterialData) -> XorResult<()> {
    if let Some(reference) = material
        .base_color_texture
        .as_ref()
        .filter(|r| is_coverage(r.recipe))
    {
        let expected = Recipe::Color {
            alpha: if matches!(
                reference.recipe,
                Recipe::Color {
                    alpha: TextureAlphaFilter::MaskAreaProbability { .. }
                }
            ) {
                TextureAlphaFilter::mask_area_probability(
                    material.alpha_cutoff,
                    material.base_color_factor[3],
                )?
            } else {
                TextureAlphaFilter::cutoff_coverage(
                    material.alpha_cutoff,
                    material.base_color_factor[3],
                )?
            },
        };
        if material.alpha_mode != crate::MaterialAlphaMode::Mask || reference.recipe != expected {
            return Err(XorError::message(
                "MASK覆盖配方必须对应基础颜色的真实阈值/因子，不得用于其他槽",
            ));
        }
    }
    // 原texture_references以基础颜色为首；其余槽即使引用同一图也不能借MASK用途。
    if material
        .texture_references()
        .skip(usize::from(material.base_color_texture.is_some()))
        .any(|r| is_coverage(r.recipe))
    {
        return Err(XorError::message(
            "MASK覆盖用途只能绑定基础颜色，不能复用于其他材质槽",
        ));
    }
    Ok(())
}
