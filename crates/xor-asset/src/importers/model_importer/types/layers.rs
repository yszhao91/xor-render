//! 既有涂层/高光模型组；保持旧字段与引用顺序。
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelClearcoatData {
    pub parameters: crate::ClearcoatParameters,
    pub factor_texture: Option<ModelTextureReference>,
    pub roughness_texture: Option<ModelTextureReference>,
    pub normal_texture: Option<ModelTextureReference>,
}
impl ModelClearcoatData {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        [
            &self.factor_texture,
            &self.roughness_texture,
            &self.normal_texture,
        ]
        .into_iter()
        .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        for reference in self.texture_references() {
            reference.validate()?;
        }
        if [&self.factor_texture, &self.roughness_texture]
            .into_iter()
            .flatten()
            .any(|r| r.recipe != TextureMipRecipe::LinearData)
            || self.normal_texture.as_ref().is_some_and(|r| {
                r.recipe
                    != TextureMipRecipe::TangentNormal {
                        source_y: TextureNormalY::Positive,
                    }
            })
        {
            return Err(XorError::message("模型涂层必须为线性R/G和+Y法线用途"));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelSpecularData {
    pub parameters: crate::SpecularParameters,
    pub factor_texture: Option<ModelTextureReference>,
    pub color_texture: Option<ModelTextureReference>,
}
impl ModelSpecularData {
    /// 两引用只追加于原八槽之后，factor为A线性data，color为sRGB RGB。
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        [&self.factor_texture, &self.color_texture]
            .into_iter()
            .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        for reference in self.texture_references() {
            reference.validate()?;
        }
        if self
            .factor_texture
            .as_ref()
            .is_some_and(|r| r.recipe != TextureMipRecipe::LinearData)
            || self.color_texture.as_ref().is_some_and(|r| {
                r.recipe
                    != TextureMipRecipe::Color {
                        alpha: TextureAlphaFilter::Independent,
                    }
            })
        {
            return Err(XorError::message("模型高光必须为A线性data和sRGB颜色用途"));
        }
        Ok(())
    }
}
