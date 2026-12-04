//! StaticUv0 glTF冷导入：来源捕获、节点烘焙、图片和有界模型载荷。
use super::{texture_bc7::Bc7Encoder, texture_importer::TextureImporter};
use crate::{
    asset_id::AssetId,
    import_pipeline::{AssetImporter, ImportOptions},
};
use std::{path::Path, sync::Arc};
use xor_base::{XorError, XorResult};
mod artifact;
mod clearcoat;
mod coordinates;
mod dynamic;
pub use dynamic::{
    decode_model_dynamic_scene, encode_model_dynamic_scene, encoded_model_dynamic_scene_byte_len,
    model_dynamic_scene_working_bytes, model_skin_binding_logical_bytes, plan_model_dynamic_scene,
    probe_model_dynamic_scene, validate_model_dynamic_scene, validate_model_skin_binding,
    validate_model_skin_binding_positions, ModelDynamicSceneProbe, ModelDynamicSceneReadPlan,
};
mod geometry;
mod glass;
mod images;
mod importer;
mod loader;
mod material;
mod morph;
pub use morph::{
    decode_model_morph_targets, encode_model_morph_targets, encoded_model_morph_targets_byte_len,
    model_morph_targets_working_bytes, plan_model_morph_targets, validate_model_morph_targets,
    ModelMorphTargetsReadPlan,
};
mod material_extensions;
mod payload;
mod primitive;
mod sampler;
mod scene;
mod settings;
mod source;
pub use source::prototype::{
    plan_model_prototype, query_model_nodes, ModelNodeQuery, ModelNodeSummary,
    ModelPrototypeOrigin, ModelPrototypePlan, ModelPrototypeRecipe,
};
mod specular;
mod strict;
mod surface_layers;
mod tangent_policy;
mod tangents;
mod transform;
mod types;
pub use payload::{decode_model_payload, encode_model_payload, validate_encoded_model_payload};
pub use settings::{ModelImportLimits, ModelImportSettings};
pub use tangent_policy::{ModelTangentDiagnostics, ModelTangentPolicy};
pub use types::{
    MaterialData, MeshData, ModelAnisotropyData, ModelClearcoatData, ModelData, ModelImageAsset,
    ModelMorphTarget, ModelPrimitiveSource, ModelSheenData, ModelSourceKind, ModelSpecularData,
    ModelTextureReference, ModelTransmissionData, ModelVolumeData, VertexData,
    MODEL_MORPH_TARGET_LIMIT,
};
pub use types::{
    ModelAnimationChannel, ModelAnimationClip, ModelAnimationInterpolation, ModelAnimationSampler,
    ModelAnimationTarget, ModelAnimationValues, ModelDynamicNode, ModelDynamicScene,
    ModelJointBounds, ModelNodeTransform, ModelSkin, ModelSkinBinding, ModelSkinVertex,
};

/// 一次冷导入的装配；默认不加载任何原生BC编码器。
pub struct ModelImporter {
    default_settings: ModelImportSettings,
    limits: ModelImportLimits,
    textures: TextureImporter,
}
impl ModelImporter {
    pub fn new() -> Self {
        Self {
            default_settings: Default::default(),
            limits: Default::default(),
            textures: TextureImporter::new(),
        }
    }
    pub fn with_settings(mut self, settings: ModelImportSettings) -> Self {
        self.default_settings = settings;
        self
    }
    pub fn with_limits(mut self, limits: ModelImportLimits) -> Self {
        self.limits = limits;
        self
    }
    pub fn with_bc7_encoder(mut self, encoder: Arc<dyn Bc7Encoder>) -> Self {
        self.textures = self.textures.with_bc7_encoder(encoder);
        self
    }
    /// 独立调用按模型父目录限制外部来源；生产Cook传入项目root。
    pub fn load_model(&self, path: &Path, settings: &ModelImportSettings) -> XorResult<ModelData> {
        self.load_captured(path, settings, None)
            .map(|(model, _)| model)
    }
}
impl Default for ModelImporter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "model_importer/tests.rs"]
mod tests;
