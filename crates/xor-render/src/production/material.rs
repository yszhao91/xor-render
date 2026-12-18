//! 生产材质资产、实例和已解析材质合同。

pub use xor_asset::MaterialAlphaMode as RenderAlphaMode;
pub use xor_asset::{
    MaterialTextureCoordinates, MaterialTextureSamplers, TextureAddressMode, TextureMagFilter,
    TextureMinFilter, TextureSamplerDescriptor, TextureUvTransform,
};

#[path = "material/glass.rs"]
mod glass;
#[path = "material/named.rs"]
pub(crate) mod named;
#[path = "material/program.rs"]
mod program;
#[path = "material/surface.rs"]
mod surface;
#[path = "material/surface_layers.rs"]
mod surface_layers;
#[path = "material/textures.rs"]
mod textures;
#[path = "material/validation.rs"]
mod validation;
pub use program::MaterialProgramOverride;
pub use surface::RenderMaterialSurface;
pub use textures::RenderMaterialTextures;
pub use validation::RenderMaterialValidationError;

#[derive(Debug, Clone, PartialEq)]
pub struct RenderMaterialAsset {
    /// 同一程序接口的显式命名覆盖，语义由xor-xsl唯一Owner解析。
    pub named_parameters: xor_xsl::MaterialParameterOverrides,
    pub key: String,
    pub revision: u64,
    pub label: String,
    pub surface: RenderMaterialSurface,
    pub textures: RenderMaterialTextures,
    /// 同Ready的已校验不可变程序；None保持内建表面。
    pub program: Option<std::sync::Arc<xor_asset::ReadyMaterialProgram>>,
}

impl RenderMaterialAsset {
    /// 域从唯一已核程序用途导出；没有并行Post目录或第二份domain状态。
    pub fn domain(&self) -> xor_asset::MaterialDomain {
        if self
            .program
            .as_ref()
            .is_some_and(|p| p.post_process().is_some())
        {
            xor_asset::MaterialDomain::PostProcess
        } else {
            xor_asset::MaterialDomain::Surface
        }
    }
    pub fn surface_program(&self) -> Option<&std::sync::Arc<xor_asset::CompiledMaterialProgram>> {
        self.program
            .as_deref()
            .and_then(xor_asset::ReadyMaterialProgram::surface)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderMaterialOverrides {
    /// 空集继承；Set/Reset保留明确作者语义。
    pub named_parameters: xor_xsl::MaterialParameterOverrides,
    pub base_color: Option<[f32; 4]>,
    pub metallic: Option<f32>,
    pub roughness: Option<f32>,
    pub emissive_color: Option<[f32; 3]>,
    pub emissive_strength: Option<f32>,
    pub normal_scale: Option<f32>,
    pub occlusion_strength: Option<f32>,
    pub unlit: Option<bool>,
    pub double_sided: Option<bool>,
    pub alpha_mode: Option<RenderAlphaMode>,
    pub alpha_cutoff: Option<f32>,
    /// None继承；Some(HardCutoff)是明确恢复旧覆盖模式。
    pub mask_coverage: Option<xor_asset::MaterialMaskCoverage>,
    pub textures: RenderMaterialTextures,
    /// None继承父层；Some按字段覆盖，显式零因子不会恢复父值。
    pub clearcoat: Option<xor_asset::ClearcoatParameterOverrides>,
    /// None继承；Some(默认描述)仍保留显式扩展身份。
    pub specular: Option<xor_asset::SpecularParameterOverrides>,
    pub ior: Option<f32>,
    /// None继承；Some零因子是明确关闭；距离Some(Infinite)是无限重置。
    pub transmission: Option<xor_asset::TransmissionParameterOverrides>,
    pub volume: Option<xor_asset::VolumeParameterOverrides>,
    /// None继承；Some零强度/颜色仍保留独立表面层声明。
    pub anisotropy: Option<xor_asset::AnisotropyParameterOverrides>,
    pub sheen: Option<xor_asset::SheenParameterOverrides>,
    /// None继承父程序，Disabled明确恢复内建，Program完整替换。
    pub program: Option<MaterialProgramOverride>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderMaterialInstanceAsset {
    pub key: String,
    pub revision: u64,
    pub label: String,
    pub parent: String,
    pub overrides: RenderMaterialOverrides,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedRenderMaterial {
    /// 仅在解析具体对象的材质槽后启用，资产库和共享父材质保持关闭。
    pub thin_diffuse_from_alpha: bool,
    /// 已按真实程序接口解析的不可变typed cells。
    pub named_parameters: xor_xsl::MaterialParameterBindings,
    pub key: String,
    pub revision: u64,
    pub label: String,
    pub surface: RenderMaterialSurface,
    pub textures: RenderMaterialTextures,
    /// 同Ready的已校验不可变程序；None保持内建表面。
    pub program: Option<std::sync::Arc<xor_asset::CompiledMaterialProgram>>,
}

impl ResolvedRenderMaterial {
    pub fn inline(key: impl Into<String>, surface: RenderMaterialSurface) -> Self {
        Self {
            thin_diffuse_from_alpha: false,
            key: key.into(),
            revision: 0,
            label: "Inline Material".to_string(),
            surface,
            textures: RenderMaterialTextures::default(),
            program: None,
            named_parameters: Default::default(),
        }
    }
}

#[cfg(test)]
#[path = "material/clearcoat_tests.rs"]
mod clearcoat_tests;
#[cfg(test)]
#[path = "material/glass_tests.rs"]
mod glass_tests;
#[cfg(test)]
#[path = "material/surface_layer_tests.rs"]
mod surface_layer_tests;
#[cfg(test)]
#[path = "material/tests.rs"]
mod tests;
