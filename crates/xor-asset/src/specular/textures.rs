//! factor读取A线性数据，color读取sRGB RGB；resolved资源键同样接受。
use super::{SpecularTextureCoordinates, SpecularTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialSpecularTextures {
    pub factor: Option<String>,
    pub color: Option<String>,
    #[serde(skip_serializing_if = "SpecularTextureSamplers::is_empty")]
    pub samplers: SpecularTextureSamplers,
    #[serde(skip_serializing_if = "SpecularTextureCoordinates::is_empty")]
    pub coordinates: SpecularTextureCoordinates,
}
impl MaterialSpecularTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [self.factor.as_deref(), self.color.as_deref()]
            .into_iter()
            .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|name| name.trim().is_empty()) {
            return Err(XorError::message("高光纹理引用不能为空"));
        }
        Ok(())
    }
}
