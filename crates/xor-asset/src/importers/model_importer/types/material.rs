//! 完整十二槽与稀疏source材料身份；不承载层参数实现。
use super::*;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<ModelAnisotropyData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheen: Option<ModelSheenData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transmission: Option<ModelTransmissionData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<ModelVolumeData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ior: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<ModelSpecularData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<ModelClearcoatData>,
    pub name: String,
    pub source_index: Option<u32>,
    pub base_color_texture: Option<ModelTextureReference>,
    pub metallic_roughness_texture: Option<ModelTextureReference>,
    pub normal_texture: Option<ModelTextureReference>,
    pub occlusion_texture: Option<ModelTextureReference>,
    pub emissive_texture: Option<ModelTextureReference>,
    pub base_color_factor: [f32; 4],
    pub metallic_factor: f32,
    pub roughness_factor: f32,
    /// glTF 自发光乘数，无量纲。缺省沿用核心材质合同，显式零保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emissive_strength: Option<f32>,
    pub emissive_factor: [f32; 3],
    pub double_sided: bool,
    pub alpha_mode: crate::MaterialAlphaMode,
    pub alpha_cutoff: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
}
impl MaterialData {
    /// 模型覆盖语义由唯一基础颜色用途承载；不另存可与recipe失配的状态。
    pub fn mask_coverage(&self) -> crate::MaterialMaskCoverage {
        if self.base_color_texture.as_ref().is_some_and(|r| {
            matches!(
                r.recipe,
                crate::TextureMipRecipe::Color {
                    alpha: crate::TextureAlphaFilter::MaskAreaProbability { .. }
                }
            )
        }) {
            crate::MaterialMaskCoverage::AreaHash
        } else {
            crate::MaterialMaskCoverage::HardCutoff
        }
    }
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        [
            &self.base_color_texture,
            &self.metallic_roughness_texture,
            &self.normal_texture,
            &self.occlusion_texture,
            &self.emissive_texture,
        ]
        .into_iter()
        .flatten()
        .chain(
            self.clearcoat
                .iter()
                .flat_map(ModelClearcoatData::texture_references),
        )
        .chain(
            self.specular
                .iter()
                .flat_map(ModelSpecularData::texture_references),
        )
        .chain(
            self.transmission
                .iter()
                .flat_map(ModelTransmissionData::texture_references),
        )
        .chain(
            self.volume
                .iter()
                .flat_map(ModelVolumeData::texture_references),
        )
        .chain(
            self.anisotropy
                .iter()
                .flat_map(ModelAnisotropyData::texture_references),
        )
        .chain(
            self.sheen
                .iter()
                .flat_map(ModelSheenData::texture_references),
        )
    }
    /// 基础法线优先，否则涂层法线；Importer和Render mapper复用同一来源。
    pub fn tangent_texture_reference(&self) -> Option<&ModelTextureReference> {
        self.normal_texture.as_ref().or_else(|| {
            self.clearcoat
                .as_ref()
                .and_then(|c| c.normal_texture.as_ref())
        })
    }
}
