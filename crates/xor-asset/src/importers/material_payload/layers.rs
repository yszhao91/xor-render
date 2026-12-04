//! 当前表面各层作者值校验；实例继承的最终Unlit互斥仍由resolved材质复核。
use super::*;
impl MaterialPayload {
    pub(super) fn validate_layers(&self) -> XorResult<()> {
        self.validate_surface_layers()?;
        if let Some(c) = &self.parameters.clearcoat {
            c.validate()?;
        }
        if let Some(c) = &self.textures.clearcoat {
            c.validate()?;
        }
        if let Some(ior) = self.parameters.ior {
            crate::validate_material_ior(ior)?;
        }
        if let Some(s) = &self.parameters.specular {
            s.validate()?;
        }
        if let Some(s) = &self.textures.specular {
            s.validate()?;
        }
        if let Some(t) = &self.parameters.transmission {
            t.validate()?;
        }
        if let Some(v) = &self.parameters.volume {
            v.validate()?;
        }
        if let Some(t) = &self.textures.transmission {
            t.validate()?;
        }
        if let Some(v) = &self.textures.volume {
            v.validate()?;
        }
        if self.parameters.unlit == Some(true)
            && (self.parameters.ior.is_some()
                || self.parameters.specular.is_some()
                || self.textures.specular.is_some()
                || self.parameters.transmission.is_some()
                || self.parameters.volume.is_some()
                || self.textures.transmission.is_some()
                || self.textures.volume.is_some())
        {
            return Err(XorError::message("Unlit与IOR/高光扩展互斥"));
        }
        Ok(())
    }
}
