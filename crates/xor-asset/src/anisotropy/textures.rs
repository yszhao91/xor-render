//! 方向RG与强度B共同使用LinearData；resolved资源键同样接受。
use super::{AnisotropyTextureCoordinates, AnisotropyTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialAnisotropyTextures {
    pub texture: Option<String>,
    #[serde(skip_serializing_if = "AnisotropyTextureSamplers::is_empty")]
    pub samplers: AnisotropyTextureSamplers,
    #[serde(skip_serializing_if = "AnisotropyTextureCoordinates::is_empty")]
    pub coordinates: AnisotropyTextureCoordinates,
}
impl MaterialAnisotropyTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [self.texture.as_deref()].into_iter().flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|name| name.trim().is_empty()) {
            return Err(XorError::message("各向异性纹理引用不能为空"));
        }
        Ok(())
    }
}
