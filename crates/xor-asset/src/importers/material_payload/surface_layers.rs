//! 当前各向异性/Sheen层；None继承，实例最终Unlit冲突由resolved材质复核。
use super::*;
impl MaterialPayload {
    pub(super) fn validate_surface_layers(&self) -> XorResult<()> {
        let present = self.parameters.anisotropy.is_some()
            || self.parameters.sheen.is_some()
            || self.textures.anisotropy.is_some()
            || self.textures.sheen.is_some();
        if present && self.parameters.unlit == Some(true) {
            return Err(XorError::message("各向异性/Sheen与Unlit规范互斥"));
        }
        if let Some(v) = &self.parameters.anisotropy {
            v.validate()?;
        }
        if let Some(v) = &self.parameters.sheen {
            v.validate()?;
        }
        if let Some(v) = &self.textures.anisotropy {
            v.validate()?;
        }
        if let Some(v) = &self.textures.sheen {
            v.validate()?;
        }
        Ok(())
    }
}
