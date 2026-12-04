//! 厚度G使用LinearData；resolved资源键同样接受。
use super::{VolumeTextureCoordinates, VolumeTextureSamplers};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialVolumeTextures {
    pub thickness: Option<String>,
    #[serde(skip_serializing_if = "VolumeTextureSamplers::is_empty")]
    pub samplers: VolumeTextureSamplers,
    #[serde(skip_serializing_if = "VolumeTextureCoordinates::is_empty")]
    pub coordinates: VolumeTextureCoordinates,
}
impl MaterialVolumeTextures {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [self.thickness.as_deref()].into_iter().flatten()
    }
    pub fn validate(&self) -> XorResult<()> {
        self.coordinates.validate()?;
        if self.dependencies().any(|name| name.trim().is_empty()) {
            return Err(XorError::message("透射/体积纹理引用不能为空"));
        }
        Ok(())
    }
}
