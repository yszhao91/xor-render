//! 透射R使用LinearData；resolved资源键同样接受。
use super::{TransmissionTextureCoordinates, TransmissionTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialTransmissionTextures {
    pub factor: Option<String>,
    #[serde(skip_serializing_if = "TransmissionTextureSamplers::is_empty")]
    pub samplers: TransmissionTextureSamplers,
    #[serde(skip_serializing_if = "TransmissionTextureCoordinates::is_empty")]
    pub coordinates: TransmissionTextureCoordinates,
}
impl MaterialTransmissionTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [self.factor.as_deref()].into_iter().flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|name| name.trim().is_empty()) {
            return Err(XorError::message("透射/体积纹理引用不能为空"));
        }
        Ok(())
    }
}
