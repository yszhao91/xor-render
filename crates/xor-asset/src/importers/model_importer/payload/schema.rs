//! wire只保存身份/引用/floatbits；不直接Serde整个ModelData或几何padding。
use super::*;
use serde::{Deserialize, Serialize};
pub(super) mod glass;
mod layers;
mod material;
mod surface_layers;
use glass::{Transmission, Volume};
use layers::{Clearcoat, Specular};
use surface_layers::{Anisotropy, Sheen};
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Span {
    pub offset: u64,
    pub bytes: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mesh {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph_targets: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_transform: Option<[u64; 9]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin_binding: Option<SkinBinding>,
    pub name: String,
    pub source: ModelPrimitiveSource,
    pub material_index: Option<u32>,
    pub vertices: u32,
    pub indices: u32,
    pub bank: Span,
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_uv1: bool,
    #[serde(default)]
    pub tangent_diagnostics: ModelTangentDiagnostics,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Image {
    pub image: u32,
    pub recipe: crate::TextureMipRecipe,
    pub bank: Span,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Material {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<Anisotropy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheen: Option<Sheen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transmission: Option<Transmission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<Volume>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ior: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<Specular>,
    pub name: String,
    pub source_index: Option<u32>,
    pub textures: [Option<ModelTextureReference>; 5],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<Clearcoat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emissive_strength: Option<u32>,
    pub factors: [u32; 12],
    pub double_sided: bool,
    pub alpha_mode: super::super::super::MaterialAlphaMode,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Metadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_scene: Option<Span>,
    pub source_kind: ModelSourceKind,
    pub selected_scene: Option<u32>,
    pub source_material_count: u32,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SkinBinding {
    pub skin: u32,
    pub joint_bounds: Vec<Option<[u32; 6]>>,
}
