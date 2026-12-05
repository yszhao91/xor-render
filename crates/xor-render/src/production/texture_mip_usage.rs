//! 验证实际resolved十五槽用途；旧None兼容，不提升未用槽依赖。
use super::RenderMaterialTextures;
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe};

/// 纹理存在性仍由既有严格闭包负责；本错误只描述显式来源与实际采样槽冲突。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTextureMipUsageError {
    pub texture_key: String,
    pub slot: &'static str,
    pub reason: &'static str,
}

impl std::fmt::Display for RenderTextureMipUsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "纹理{}用于{}无效：{}",
            self.texture_key, self.slot, self.reason
        )
    }
}
impl std::error::Error for RenderTextureMipUsageError {}

/// lookup借当前或同次未来获准目录；缺键与无provenance均不改变旧存在性规则。
pub fn validate_material_texture_mip_usage(
    textures: &RenderMaterialTextures,
    mut lookup: impl FnMut(&str) -> Option<TextureMipProvenance>,
) -> Result<(), RenderTextureMipUsageError> {
    let slots = [
        "base_color",
        "normal",
        "metallic_roughness",
        "occlusion",
        "emissive",
        "coat_factor",
        "coat_roughness",
        "coat_normal",
        "specular_factor",
        "specular_color",
        "transmission_factor",
        "volume_thickness",
        "anisotropy",
        "sheen_color",
        "sheen_roughness",
    ];
    for (slot, key) in slots.into_iter().zip(textures.texture_name_slots()) {
        let Some(key) = key else {
            continue;
        };
        let Some(provenance) = lookup(key) else {
            continue;
        };
        // 实际srgb由作者冷校验负责；false只借唯一方法拒绝未知版本/显式Legacy。
        provenance
            .validate(false)
            .map_err(|_| RenderTextureMipUsageError {
                texture_key: key.into(),
                slot,
                reason: "mip来源版本或显式配方无效",
            })?;
        let valid = match provenance.recipe() {
            TextureMipRecipe::LegacyBytes => true,
            // 覆盖率只服务表面覆盖；不能将Cutoff算法误用于发光或数据槽。
            TextureMipRecipe::Color {
                alpha:
                    TextureAlphaFilter::CutoffCoverage { .. }
                    | TextureAlphaFilter::MaskAreaProbability { .. },
            } => slot == "base_color",
            TextureMipRecipe::Color { .. } => {
                matches!(
                    slot,
                    "base_color" | "emissive" | "specular_color" | "sheen_color"
                )
            }
            TextureMipRecipe::LinearData => matches!(
                slot,
                "metallic_roughness"
                    | "occlusion"
                    | "coat_factor"
                    | "coat_roughness"
                    | "specular_factor"
                    | "transmission_factor"
                    | "volume_thickness"
                    | "anisotropy"
                    | "sheen_roughness"
            ),
            TextureMipRecipe::TangentNormal { .. } => matches!(slot, "normal" | "coat_normal"),
        };
        if !valid {
            return Err(RenderTextureMipUsageError {
                texture_key: key.into(),
                slot,
                reason: "显式Color/Data/Normal配方与实际采样槽不匹配",
            });
        }
    }
    Ok(())
}
