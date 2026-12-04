//! 模型局部身份；图片角色和滤波语义直接复用唯一纹理配方。
use crate::{TextureAlphaFilter, TextureMipRecipe, TextureNormalY, TexturePayload};
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
mod dynamic;
mod glass;
mod layers;
pub use dynamic::*;
mod material;
mod morph;
pub use morph::{ModelMorphTarget, MODEL_MORPH_TARGET_LIMIT};
mod surface_layers;
pub use glass::{ModelTransmissionData, ModelVolumeData};
pub use layers::{ModelClearcoatData, ModelSpecularData};
pub use material::MaterialData;
pub use surface_layers::{ModelAnisotropyData, ModelSheenData};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelSourceKind {
    StaticScene,
    DynamicScene,
    MeshLibrary,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPrimitiveSource {
    pub node: Option<u32>,
    pub mesh: u32,
    pub primitive: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelTextureReference {
    pub image: u32,
    pub recipe: TextureMipRecipe,
    #[serde(
        default,
        skip_serializing_if = "crate::TextureSamplerDescriptor::is_default"
    )]
    pub sampler: crate::TextureSamplerDescriptor,
    #[serde(default, skip_serializing_if = "crate::TextureUvTransform::is_default")]
    pub uv_transform: crate::TextureUvTransform,
}
impl ModelTextureReference {
    /// 同一父修订、图片和用途只有一个稳定子键；不猜texture_N字符串。
    pub fn asset_key(&self, parent_key: &str) -> XorResult<String> {
        self.validate()?;
        Ok(format!(
            "{parent_key}#image:{}:{}",
            self.image,
            self.recipe.metadata_value().expect("非Legacy已验证")
        ))
    }
    /// 稳定局部后缀的唯一反解析；不接受leading zero或另一套用途命名。
    pub fn from_suffix(suffix: &str) -> XorResult<Self> {
        let parts = suffix
            .strip_prefix("image:")
            .and_then(|s| s.split_once(':'))
            .ok_or_else(|| XorError::message("模型图片后缀无效"))?;
        let image: u32 = parts
            .0
            .parse()
            .map_err(|_| XorError::message("模型图片索引无效"))?;
        if image.to_string() != parts.0 {
            return Err(XorError::message("模型图片索引非canonical"));
        }
        let recipe = TextureMipRecipe::from_metadata(Some(parts.1))?;
        let result = Self {
            image,
            recipe,
            sampler: Default::default(),
            uv_transform: Default::default(),
        };
        result.validate()?;
        Ok(result)
    }
    pub(super) fn validate(&self) -> XorResult<()> {
        self.uv_transform.validate()?;
        match self.recipe {
            TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::Independent,
            }
            | TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::CutoffCoverage { .. },
            }
            | TextureMipRecipe::Color {
                alpha: TextureAlphaFilter::MaskAreaProbability { .. },
            }
            | TextureMipRecipe::LinearData
            | TextureMipRecipe::TangentNormal {
                source_y: TextureNormalY::Positive,
            } => {
                if let TextureMipRecipe::Color { alpha } = self.recipe {
                    alpha.validate()?;
                }
                Ok(())
            }
            _ => Err(XorError::message(
                "StaticUv0只允许独立/明确MASK覆盖颜色、线性数据和+Y法线图片角色",
            )),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct ModelImageAsset {
    pub image: u32,
    pub recipe: TextureMipRecipe,
    pub texture: TexturePayload,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// 实际保留的第二UV；空数组表示旧顶点只有UV0。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uv1: Vec<[f32; 2]>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshData {
    /// 同基元完成后的顶点；旧资产省略此目录保持原载荷。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub morph_targets: Vec<ModelMorphTarget>,
    /// None保持原static；Some是完成后顶点的同skin配对。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_binding: Option<ModelSkinBinding>,
    /// None未捕获原节点尺度；仅Volume存在时从同次bake捕获，不能暗作单位阵。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_transform: Option<crate::ModelVolumeTransform>,
    pub name: String,
    pub vertices: VertexData,
    pub indices: Vec<u32>,
    /// None是规范默认材质，不能当成显式索引0。
    pub material_index: Option<usize>,
    pub source: ModelPrimitiveSource,
    /// 缺省旧v2载荷是零计数Strict；不增加48B顶点bank字段。
    #[serde(default)]
    pub tangent_diagnostics: super::ModelTangentDiagnostics,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ModelData {
    pub dynamic_scene: Option<ModelDynamicScene>,
    pub meshes: Vec<MeshData>,
    pub materials: Vec<MaterialData>,
    pub source_kind: ModelSourceKind,
    pub selected_scene: Option<u32>,
    pub source_material_count: u32,
    pub images: Vec<ModelImageAsset>,
}
