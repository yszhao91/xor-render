//! Sheen color读取sRGB RGB，roughness读取A线性数据；resolved资源键同样接受。
use super::{SheenTextureCoordinates, SheenTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialSheenTextures {
    pub color: Option<String>,
    pub roughness: Option<String>,
    #[serde(skip_serializing_if = "SheenTextureSamplers::is_empty")]
    pub samplers: SheenTextureSamplers,
    #[serde(skip_serializing_if = "SheenTextureCoordinates::is_empty")]
    pub coordinates: SheenTextureCoordinates,
}
impl MaterialSheenTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [self.color.as_deref(), self.roughness.as_deref()]
            .into_iter()
            .flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|name| name.trim().is_empty()) {
            return Err(XorError::message("Sheen纹理引用不能为空"));
        }
        Ok(())
    }
}
