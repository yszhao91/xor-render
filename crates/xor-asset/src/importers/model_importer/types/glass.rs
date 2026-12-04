//! 两个线性用途只追加原十槽；不改图片和tangent来源身份。
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelTransmissionData {
    pub parameters: crate::TransmissionParameters,
    pub factor_texture: Option<ModelTextureReference>,
}
impl ModelTransmissionData {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        self.factor_texture.iter()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        check(self.factor_texture.as_ref())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelVolumeData {
    pub parameters: crate::VolumeParameters,
    pub thickness_texture: Option<ModelTextureReference>,
}
impl ModelVolumeData {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        self.thickness_texture.iter()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.parameters.validate()?;
        check(self.thickness_texture.as_ref())
    }
}
fn check(reference: Option<&ModelTextureReference>) -> XorResult<()> {
    if let Some(value) = reference {
        value.validate()?;
        if value.recipe != TextureMipRecipe::LinearData {
            return Err(XorError::message("透射R与体积G必须使用LinearData"));
        }
    }
    Ok(())
}
