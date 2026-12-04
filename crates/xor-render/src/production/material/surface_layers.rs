//! 两个表面层复用资产参数/采样语义；只在明确Some时继承或重置。
use super::{
    RenderMaterialOverrides, RenderMaterialSurface, RenderMaterialTextures,
    RenderMaterialValidationError, ResolvedRenderMaterial,
};

impl RenderMaterialSurface {
    /// 冷边界验证完整新层；纹理组单独存在也保留声明，零因子不绕过资格。
    pub fn validate_surface_layers(
        &self,
        textures: &RenderMaterialTextures,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(a) = &self.anisotropy {
            a.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidAnisotropy)?;
        }
        if let Some(s) = &self.sheen {
            s.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSheen)?;
        }
        textures.validate_surface_layer_coordinates()?;
        if self.unlit
            && (self.anisotropy.is_some()
                || self.sheen.is_some()
                || textures.anisotropy.is_some()
                || textures.sheen.is_some())
        {
            return Err(RenderMaterialValidationError::SurfaceLayersWithUnlit);
        }
        Ok(())
    }
}

impl RenderMaterialTextures {
    pub(super) fn validate_surface_layer_coordinates(
        &self,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(a) = &self.anisotropy {
            a.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidAnisotropy)?;
        }
        if let Some(s) = &self.sheen {
            s.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSheen)?;
        }
        Ok(())
    }
    pub(super) fn surface_layers_used_uv1(&self) -> bool {
        self.anisotropy
            .as_ref()
            .is_some_and(|a| a.texture.is_some() && a.coordinates.resolved()[0].tex_coord == 1)
            || self.sheen.as_ref().is_some_and(|s| {
                [&s.color, &s.roughness]
                    .into_iter()
                    .zip(s.coordinates.resolved())
                    .any(|(key, uv)| key.is_some() && uv.tex_coord == 1)
            })
    }
}

impl RenderMaterialOverrides {
    pub(in crate::production) fn validate_surface_layer_overrides(
        &self,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(a) = &self.anisotropy {
            a.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidAnisotropy)?;
        }
        if let Some(s) = &self.sheen {
            s.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSheen)?;
        }
        self.textures.validate_surface_layer_coordinates()
    }

    /// 编译继承的私有未来值才调用；非法组先拒绝，不发布部分解析材质。
    pub(in crate::production) fn apply_surface_layers(
        &self,
        material: &mut ResolvedRenderMaterial,
    ) -> Result<(), String> {
        self.validate_surface_layer_overrides()
            .map_err(|e| e.to_string())?;
        if let Some(a) = &self.anisotropy {
            let mut value = material.surface.anisotropy.unwrap_or_default();
            a.apply_to(&mut value).map_err(|e| e.to_string())?;
            material.surface.anisotropy = Some(value);
        }
        if let Some(s) = &self.sheen {
            let mut value = material.surface.sheen.unwrap_or_default();
            s.apply_to(&mut value).map_err(|e| e.to_string())?;
            material.surface.sheen = Some(value);
        }
        if let Some(a) = &self.textures.anisotropy {
            let target = material
                .textures
                .anisotropy
                .get_or_insert_with(Default::default);
            if let Some(key) = &a.texture {
                target.texture = Some(key.clone());
            }
            target.coordinates.apply_overrides(&a.coordinates);
            target.samplers.apply_overrides(&a.samplers);
        }
        if let Some(s) = &self.textures.sheen {
            let target = material.textures.sheen.get_or_insert_with(Default::default);
            if let Some(key) = &s.color {
                target.color = Some(key.clone());
            }
            if let Some(key) = &s.roughness {
                target.roughness = Some(key.clone());
            }
            target.coordinates.apply_overrides(&s.coordinates);
            target.samplers.apply_overrides(&s.samplers);
        }
        Ok(())
    }
}
