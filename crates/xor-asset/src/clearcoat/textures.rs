//! 涂层实际三引用与用途；空字符串沿原材质合同拒绝。
use super::{ClearcoatTextureCoordinates, ClearcoatTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialClearcoatTextures {
    pub factor: Option<String>,
    pub roughness: Option<String>,
    pub normal: Option<String>,
    #[serde(skip_serializing_if = "ClearcoatTextureSamplers::is_empty")]
    pub samplers: ClearcoatTextureSamplers,
    #[serde(skip_serializing_if = "ClearcoatTextureCoordinates::is_empty")]
    pub coordinates: ClearcoatTextureCoordinates,
}
impl MaterialClearcoatTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [
            self.factor.as_deref(),
            self.roughness.as_deref(),
            self.normal.as_deref(),
        ]
        .into_iter()
        .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|k| k.trim().is_empty()) {
            return Err(XorError::message("涂层纹理引用不能为空"));
        }
        Ok(())
    }
}
