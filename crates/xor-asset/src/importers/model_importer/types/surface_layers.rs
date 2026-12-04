//! 十五引用只追加原十二槽；两个层仍共用原图片/配方/UV/sampler身份。
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelAnisotropyData {
    pub parameters: crate::AnisotropyParameters,
    pub texture: Option<ModelTextureReference>,
}
impl ModelAnisotropyData {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        self.texture.iter()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        if let Some(r) = &self.texture {
            r.validate()?;
            if r.recipe != TextureMipRecipe::LinearData {
                return Err(XorError::message("各向异性RG方向/B强度必须LinearData"));
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelSheenData {
    pub parameters: crate::SheenParameters,
    pub color_texture: Option<ModelTextureReference>,
    pub roughness_texture: Option<ModelTextureReference>,
}
impl ModelSheenData {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        [&self.color_texture, &self.roughness_texture]
            .into_iter()
            .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        for r in self.texture_references() {
            r.validate()?;
        }
        if self.color_texture.as_ref().is_some_and(|r| {
            r.recipe
                != TextureMipRecipe::Color {
                    alpha: TextureAlphaFilter::Independent,
                }
        }) || self
            .roughness_texture
            .as_ref()
            .is_some_and(|r| r.recipe != TextureMipRecipe::LinearData)
        {
            return Err(XorError::message(
                "Sheen RGB须sRGB，roughness A须LinearData",
            ));
        }
        Ok(())
    }
}
