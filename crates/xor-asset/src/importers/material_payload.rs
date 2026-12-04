//! 当前xor-material/12材质作者和Cook载荷。

use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// 当前唯一作者/Cook合同；旧版本已淘汰。
pub const MATERIAL_SCHEMA_V12: &str = "xor-material/12";
mod artifact;
mod domain;
pub use artifact::{MaterialCookArtifact, ReadyMaterialProgram};
pub use domain::MaterialDomain;
mod layers;
mod program;
pub use program::MaterialProgramSource;
mod source;
mod surface_layers;
mod textures;
mod validation;

/// 材质标量和颜色参数；`None` 在基础材质中使用默认值，在实例中表示继承。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialParameterPayload {
    /// 当前层唯一命名参数操作；缺项继承，Set覆盖，Reset恢复程序默认。
    #[serde(skip_serializing_if = "xor_xsl::MaterialParameterOverrides::is_empty")]
    pub named: xor_xsl::MaterialParameterOverrides,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheen: Option<crate::SheenParameterOverrides>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<crate::AnisotropyParameterOverrides>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transmission: Option<crate::TransmissionParameterOverrides>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<crate::VolumeParameterOverrides>,
    /// None继承；Some(1.5)显式重置，Some(0)保留规范特殊模式。
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::specular::author::ior"
    )]
    pub ior: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specular: Option<crate::SpecularParameterOverrides>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<crate::ClearcoatParameterOverrides>,
    pub base_color: Option<[f32; 4]>,
    pub metallic: Option<f32>,
    pub roughness: Option<f32>,
    pub emissive_color: Option<[f32; 3]>,
    pub emissive_strength: Option<f32>,
    pub normal_scale: Option<f32>,
    pub occlusion_strength: Option<f32>,
    pub unlit: Option<bool>,
    /// None继承；Some(false)显式恢复单面，不产生第二份栅格状态。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub double_sided: Option<bool>,
    pub alpha_mode: Option<super::MaterialAlphaMode>,
    pub alpha_cutoff: Option<f32>,
    /// None继承；Some(HardCutoff)明确重置父材质的面积覆盖模式。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask_coverage: Option<super::MaterialMaskCoverage>,
}

/// 标准金属度/粗糙度材质使用的纹理槽。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialTexturePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheen: Option<crate::MaterialSheenTextures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<crate::MaterialAnisotropyTextures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transmission: Option<crate::MaterialTransmissionTextures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<crate::MaterialVolumeTextures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specular: Option<crate::MaterialSpecularTextures>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<crate::MaterialClearcoatTextures>,
    pub base_color: Option<String>,
    pub normal: Option<String>,
    pub metallic_roughness: Option<String>,
    pub occlusion: Option<String>,
    pub emissive: Option<String>,
    #[serde(skip_serializing_if = "crate::MaterialTextureSamplers::is_empty")]
    pub samplers: crate::MaterialTextureSamplers,
    #[serde(skip_serializing_if = "crate::MaterialTextureCoordinates::is_empty")]
    pub coordinates: crate::MaterialTextureCoordinates,
}

/// 当前`.xmt`及其读取别名的唯一后端无关表示；不解码历史版本。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialPayload {
    /// None继承；Disabled清除；Graph为作者输入，Cook后迁为统一artifact。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph: Option<crate::MaterialGraphOverride>,
    /// 仅Cook持有的统一程序产物，作者Reader/Writer拒绝直接创作。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<MaterialCookArtifact>,
    /// 作者程序引用；Cook派生artifact，实例数据仍归此材质。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<MaterialProgramSource>,
    pub schema: String,
    pub domain: MaterialDomain,
    pub name: String,
    /// 可选父材质虚拟路径；存在时当前资产是材质实例。
    pub parent: Option<String>,
    pub parameters: MaterialParameterPayload,
    pub textures: MaterialTexturePayload,
}

impl Default for MaterialPayload {
    fn default() -> Self {
        Self {
            schema: MATERIAL_SCHEMA_V12.to_string(),
            domain: MaterialDomain::Surface,
            graph: None,
            artifact: None,
            program: None,
            name: "Material".to_string(),
            parent: None,
            parameters: MaterialParameterPayload::default(),
            textures: MaterialTexturePayload::default(),
        }
    }
}

impl MaterialPayload {
    pub fn from_toml_str(source: &str) -> XorResult<Self> {
        let declaration: toml::Value = toml::from_str(source)
            .map_err(|error| XorError::message(format!("解析材质TOML失败：{error}")))?;
        if declaration.get("schema").and_then(toml::Value::as_str) != Some(MATERIAL_SCHEMA_V12) {
            return Err(XorError::message(
                "材质TOML必须显式schema='xor-material/12'；旧版本已淘汰",
            ));
        }
        let payload: Self = declaration
            .try_into()
            .map_err(|error| XorError::message(format!("解析材质 TOML 失败：{error}")))?;
        payload.validate_author_program()?;
        payload.validate()?;
        Ok(payload)
    }
}
#[cfg(test)]
mod glass_tests;
#[cfg(test)]
mod raster_tests;
#[cfg(test)]
mod surface_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unified_tests;
