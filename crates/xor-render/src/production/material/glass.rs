//! 光学层只验证作者值与Unlit组合；不把独立Volume或OPAQUE当成非法输入。
use super::{RenderMaterialSurface, RenderMaterialTextures, RenderMaterialValidationError};
impl RenderMaterialSurface {
    /// 冷边界检查完整透射/体积及两真实槽；不修改Alpha、厚度或吸收距离。
    pub fn validate_glass(
        &self,
        textures: &RenderMaterialTextures,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(t) = &self.transmission {
            t.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidTransmission)?;
        }
        if let Some(v) = &self.volume {
            v.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidVolume)?;
        }
        if let Some(t) = &textures.transmission {
            t.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidTransmission)?;
        }
        if let Some(v) = &textures.volume {
            v.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidVolume)?;
        }
        if self.unlit
            && (self.transmission.is_some()
                || self.volume.is_some()
                || textures.transmission.is_some()
                || textures.volume.is_some())
        {
            return Err(RenderMaterialValidationError::GlassWithUnlit);
        }
        Ok(())
    }
}
