//! 材质资源身份、覆盖与公共错误；数值规则沿唯一 typed 作者合同。
use super::{RenderMaterialAsset, RenderMaterialInstanceAsset};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMaterialValidationError {
    EmptyKey,
    EmptyLabel,
    EmptyParent,
    InvalidDomain,
    NonFiniteParameter,
    ParameterOutOfRange,
    InvalidTextureCoordinates,
    InvalidNamedParameters,
    InvalidClearcoat,
    ClearcoatWithUnlit,
    InvalidSpecular,
    InvalidIor,
    SpecularWithUnlit,
    InvalidTransmission,
    InvalidVolume,
    GlassWithUnlit,
    InvalidAnisotropy,
    InvalidSheen,
    SurfaceLayersWithUnlit,
}

impl std::fmt::Display for RenderMaterialValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDomain => {
                formatter.write_str("PostProcess不能作为Surface或携带Surface状态")
            }
            Self::InvalidNamedParameters => {
                formatter.write_str("命名材质参数不满足当前真实程序接口")
            }
            Self::InvalidAnisotropy => formatter.write_str("各向异性参数或纹理描述不满足生产合同"),
            Self::InvalidSheen => formatter.write_str("Sheen参数或纹理描述不满足生产合同"),
            Self::SurfaceLayersWithUnlit => {
                formatter.write_str("无光照材质不能声明各向异性或Sheen")
            }
            Self::EmptyKey => formatter.write_str("材质资源键不能为空"),
            Self::EmptyLabel => formatter.write_str("材质显示名称不能为空"),
            Self::EmptyParent => formatter.write_str("材质实例父资源键不能为空"),
            Self::NonFiniteParameter => formatter.write_str("材质包含非有限参数"),
            Self::ParameterOutOfRange => formatter.write_str("材质参数超出生产合同范围"),
            Self::InvalidClearcoat => formatter.write_str("涂层参数或纹理描述不满足有限生产合同"),
            Self::InvalidSpecular => formatter.write_str("高光参数或纹理描述不满足生产合同"),
            Self::InvalidTransmission => formatter.write_str("透射参数或纹理描述不满足生产合同"),
            Self::InvalidVolume => formatter.write_str("体积参数或纹理描述不满足生产合同"),
            Self::GlassWithUnlit => formatter.write_str("无光照材质不能声明透射或体积扩展"),
            Self::InvalidIor => formatter.write_str("材质IOR必须有限且为0或至少1"),
            Self::SpecularWithUnlit => formatter.write_str("无光照材质不能声明IOR或高光扩展"),
            Self::ClearcoatWithUnlit => formatter.write_str("无光照材质不能同时声明涂层"),
            Self::InvalidTextureCoordinates => {
                formatter.write_str("纹理坐标集合必须为0/1且变换全部有限")
            }
        }
    }
}

impl std::error::Error for RenderMaterialValidationError {}

impl RenderMaterialAsset {
    pub fn validate(&self) -> Result<(), RenderMaterialValidationError> {
        validate_identity(&self.key, &self.label)?;
        if self.domain() == xor_asset::MaterialDomain::PostProcess {
            if self.surface != Default::default()
                || self.textures != Default::default()
                || !self.named_parameters.is_empty()
            {
                return Err(RenderMaterialValidationError::InvalidDomain);
            }
            return Ok(());
        }
        super::named::resolve(
            self.surface_program().map(|p| p.as_ref()),
            None,
            &self.named_parameters,
        )
        .map_err(|_| RenderMaterialValidationError::InvalidNamedParameters)?;
        self.textures.validate_coordinates()?;
        self.surface.validate_surface_layers(&self.textures)?;
        self.surface.validate_clearcoat(&self.textures)?;
        self.surface.validate_specular(&self.textures)?;
        self.surface.validate_glass(&self.textures)?;
        self.surface.validate()
    }
}

impl RenderMaterialInstanceAsset {
    pub fn validate(&self) -> Result<(), RenderMaterialValidationError> {
        validate_identity(&self.key, &self.label)?;
        if self.parent.trim().is_empty() {
            return Err(RenderMaterialValidationError::EmptyParent);
        }
        self.overrides.validate_surface_layer_overrides()?;
        if let Some(coat) = &self.overrides.clearcoat {
            coat.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidClearcoat)?;
        }
        if let Some(specular) = &self.overrides.specular {
            specular
                .validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSpecular)?;
        }
        if let Some(ior) = self.overrides.ior {
            xor_asset::validate_material_ior(ior)
                .map_err(|_| RenderMaterialValidationError::InvalidIor)?;
        }
        if let Some(t) = &self.overrides.transmission {
            t.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidTransmission)?;
        }
        if let Some(v) = &self.overrides.volume {
            v.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidVolume)?;
        }
        self.overrides.textures.validate_coordinates()
    }
}

fn validate_identity(key: &str, label: &str) -> Result<(), RenderMaterialValidationError> {
    if key.trim().is_empty() {
        return Err(RenderMaterialValidationError::EmptyKey);
    }
    if label.trim().is_empty() {
        return Err(RenderMaterialValidationError::EmptyLabel);
    }
    Ok(())
}
