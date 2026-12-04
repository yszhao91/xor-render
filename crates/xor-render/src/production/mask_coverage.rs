//! 实际resolved覆盖与唯一Ready配方配对；编辑器/运行包/GPU借同一语义门。
use super::{
    RenderAlphaMode, RenderMaterialSurface, RenderMaterialTextures, RenderTextureMipUsageError,
};
use xor_asset::{
    MaterialMaskCoverage as Coverage, TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe,
};

/// Hard不能消费面积概率；Area必须具备同原cutoff/factor的真实概率来源。
pub fn validate_material_mask_coverage(
    surface: &RenderMaterialSurface,
    textures: &RenderMaterialTextures,
    has_graph: bool,
    provenance: Option<TextureMipProvenance>,
) -> Result<(), RenderTextureMipUsageError> {
    let invalid = |reason| RenderTextureMipUsageError {
        texture_key: textures.base_color.clone().unwrap_or_default(),
        slot: "base_color",
        reason,
    };
    let probability = provenance.is_some_and(|p| {
        matches!(
            p.recipe(),
            TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::MaskAreaProbability { .. }
            }
        )
    });
    if surface.mask_coverage == Coverage::HardCutoff {
        return if probability {
            Err(invalid("面积概率来源不能绑定HardCutoff或其他透明模式"))
        } else {
            Ok(())
        };
    }
    if surface.alpha_mode != RenderAlphaMode::Mask
        || has_graph
        || textures.used_uv1()
        || surface.transmission.is_some()
        || surface.volume.is_some()
    {
        return Err(invalid(
            "面积AlphaHash首批只支持无自定义图的静态UV0 Mask基础PBR",
        ));
    }
    let p =
        provenance.ok_or_else(|| invalid("面积AlphaHash缺真实Ready概率来源，不能借默认纹理"))?;
    p.validate(true)
        .map_err(|_| invalid("面积概率provenance版本/参数无效"))?;
    let expected = TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::mask_area_probability(
            surface.alpha_cutoff,
            surface.base_color[3],
        )
        .map_err(|_| invalid("面积概率材质阈值/因子无效"))?,
    };
    if p.recipe() != expected {
        return Err(invalid(
            "面积概率来源必须匹配材质原cutoff/factor，不能二次相乘或降低阈值",
        ));
    }
    Ok(())
}
