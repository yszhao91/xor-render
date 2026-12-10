//! 基础表面与独立涂层作者参数；统一生产校验。
use super::{RenderAlphaMode, RenderMaterialValidationError};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RenderMaterialSurface {
    /// 作者与Unlit保留有限HDR值；PBR将Tint×材质×纹理的最终RGB约束为`[0,1]`反射率。
    /// 发光与环境辐射仍保留HDR，不受该反射率约束截断。
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive_color: [f32; 3],
    pub emissive_strength: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub unlit: bool,
    /// 双面材质关闭背面剔除，供草图、标注和薄片等无厚度几何使用。
    #[serde(default)]
    pub double_sided: bool,
    /// 模式属于覆盖/管线状态，阈值属于材质数值。
    #[serde(default)]
    pub alpha_mode: RenderAlphaMode,
    #[serde(default = "xor_asset::default_alpha_cutoff")]
    pub alpha_cutoff: f32,
    /// 独立于Blend的Mask覆盖语义；旧作者未声明仍为固定阈值。
    #[serde(
        default,
        skip_serializing_if = "xor_asset::MaterialMaskCoverage::is_hard_cutoff"
    )]
    pub mask_coverage: xor_asset::MaterialMaskCoverage,
    /// 顶层声明独立保存；None无层，Some(零因子)禁用效果但保留作者数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<xor_asset::ClearcoatParameters>,
    /// None保留旧金属粗糙度公式；Some(default)仍是明确的KHR高光扩展。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<xor_asset::SpecularParameters>,
    /// None使用旧1.5语义；0是规范方向无关Fresnel兼容模式。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ior: Option<f32>,
    /// 光学透射独立于Alpha覆盖；Some0保留声明而不开启效果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transmission: Option<xor_asset::TransmissionParameters>,
    /// 作者厚度是mesh域，吸收距离是world域；孤立声明可保存为inert。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<xor_asset::VolumeParameters>,
    /// None为旧各向同性；Some0保留KHR声明和实际切线资格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<xor_asset::AnisotropyParameters>,
    /// 独立于基础roughness的纤维层，位于MR上、clearcoat下。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheen: Option<xor_asset::SheenParameters>,
}

impl Default for RenderMaterialSurface {
    fn default() -> Self {
        Self {
            base_color: [1.0; 4],
            metallic: 0.0,
            roughness: 0.55,
            emissive_color: [1.0; 3],
            emissive_strength: 0.0,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            unlit: false,
            double_sided: false,
            alpha_mode: RenderAlphaMode::Opaque,
            alpha_cutoff: xor_asset::default_alpha_cutoff(),
            mask_coverage: Default::default(),
            clearcoat: None,
            specular: None,
            ior: None,
            transmission: None,
            volume: None,
            anisotropy: None,
            sheen: None,
        }
    }
}

impl super::ResolvedRenderMaterial {
    /// 已解析材质的静态光学声明包含表面与纹理容器；空Some也保留扩展身份。
    /// 作者程序仍须按其独立程序身份选择，不由此查询推测动态输出。
    pub fn declares_specular_extension(&self) -> bool {
        self.surface.declares_specular_extension() || self.textures.specular.is_some()
    }
}

impl RenderMaterialSurface {
    /// 表面是否显式声明Specular或IOR扩展；Some(default)仍是扩展，不能按数值当作None。
    /// 此查询不推断纹理资源；程序资格仍须同时核对实际绑定及作者程序。
    pub fn declares_specular_extension(&self) -> bool {
        self.ior.is_some() || self.specular.is_some()
    }

    /// 检查可上传数值；内联表面兼容旧数值范围，资产另由 validate 校验生产范围。
    pub fn is_finite(&self) -> bool {
        self.base_color
            .iter()
            .chain(&self.emissive_color)
            .chain([
                &self.metallic,
                &self.roughness,
                &self.emissive_strength,
                &self.normal_scale,
                &self.occlusion_strength,
                &self.alpha_cutoff,
            ])
            .all(|value| value.is_finite())
            && self
                .anisotropy
                .as_ref()
                .is_none_or(|a| a.strength.is_finite() && a.rotation.is_finite())
            && self
                .sheen
                .as_ref()
                .is_none_or(|s| s.roughness.is_finite() && s.color.iter().all(|v| v.is_finite()))
            && self.ior.is_none_or(f32::is_finite)
            && self
                .transmission
                .as_ref()
                .is_none_or(|t| t.factor.is_finite())
            && self.volume.as_ref().is_none_or(|v| {
                v.thickness.is_finite()
                    && v.attenuation_color.iter().all(|c| c.is_finite())
                    && match v.attenuation_distance {
                        xor_asset::VolumeAttenuationDistance::Infinite => true,
                        xor_asset::VolumeAttenuationDistance::Finite(d) => d.is_finite(),
                    }
            })
            && self
                .specular
                .as_ref()
                .is_none_or(|s| s.factor.is_finite() && s.color.iter().all(|v| v.is_finite()))
            && self.clearcoat.as_ref().is_none_or(|c| {
                [c.factor, c.roughness, c.normal_scale]
                    .iter()
                    .all(|v| v.is_finite())
            })
    }

    pub fn validate(&self) -> Result<(), RenderMaterialValidationError> {
        self.validate_surface_layers(&Default::default())?;
        self.validate_specular(&Default::default())?;
        self.validate_glass(&Default::default())?;
        if !self.is_finite() {
            return Err(RenderMaterialValidationError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&self.metallic)
            || !(0.0..=1.0).contains(&self.roughness)
            || !(0.0..=1.0).contains(&self.occlusion_strength)
            || !(0.0..=128.0).contains(&self.emissive_strength)
            || self.alpha_cutoff < 0.0
            || self
                .base_color
                .iter()
                .chain(&self.emissive_color)
                .any(|value| *value < 0.0)
        {
            return Err(RenderMaterialValidationError::ParameterOutOfRange);
        }
        self.validate_clearcoat(&Default::default())
    }

    /// 单独校验新增层，保旧内联MR数值兼容；冷准入仍拒绝非法层及unlit组合。
    pub fn validate_clearcoat(
        &self,
        textures: &super::RenderMaterialTextures,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(coat) = &self.clearcoat {
            coat.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidClearcoat)?;
        }
        if let Some(coat) = &textures.clearcoat {
            coat.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidClearcoat)?;
        }
        if self.unlit && (self.clearcoat.is_some() || textures.clearcoat.is_some()) {
            return Err(RenderMaterialValidationError::ClearcoatWithUnlit);
        }
        Ok(())
    }
}

impl RenderMaterialSurface {
    /// 独立严格门禁；内联旧MR范围不改，新扩展作者非法值不得被GPU clamp接受。
    pub fn validate_specular(
        &self,
        textures: &super::RenderMaterialTextures,
    ) -> Result<(), RenderMaterialValidationError> {
        if let Some(specular) = &self.specular {
            specular
                .validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSpecular)?;
        }
        if let Some(ior) = self.ior {
            xor_asset::validate_material_ior(ior)
                .map_err(|_| RenderMaterialValidationError::InvalidIor)?;
        }
        if let Some(specular) = &textures.specular {
            specular
                .validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSpecular)?;
        }
        if self.unlit
            && (self.specular.is_some() || self.ior.is_some() || textures.specular.is_some())
        {
            return Err(RenderMaterialValidationError::SpecularWithUnlit);
        }
        Ok(())
    }
}
