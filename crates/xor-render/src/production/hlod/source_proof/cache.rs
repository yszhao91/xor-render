//! 原资产冷移交的完整内容摘要；Delta只借该已验目录，不重新扫三角形或像素。
#[cfg(any(feature = "wgpu-backend", test))]
use super::context::SourceContext;
use super::invalid;
#[cfg(any(feature = "wgpu-backend", test))]
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_scene::{CanvasHlodError, CanvasSceneObject};
use crate::production::CompiledMaterialLibrary;
#[cfg(any(feature = "wgpu-backend", test))]
use crate::production::{RenderAssetSnapshot, RenderMaterialSurface, RenderMaterialTextures};
use std::collections::HashMap;

pub(super) struct SourceSlot {
    pub(super) material_slot: usize,
    pub(super) default_material: Option<String>,
    pub(super) uv1: bool,
    pub(super) tangent_valid: bool,
}
pub(super) struct SourceMesh {
    pub(super) digest: Option<[u8; 32]>,
    pub(super) slots: Vec<SourceSlot>,
}
pub(super) struct SourceLod {
    pub(super) digest: [u8; 32],
    pub(super) levels: Vec<String>,
}
/// 派生内容索引，不保存作者对象或可变像素；原资产目录依然是唯一权威。
pub(crate) struct HlodAssetDigests {
    pub(super) meshes: HashMap<String, SourceMesh>,
    pub(super) textures: HashMap<String, [u8; 32]>,
    pub(super) lods: HashMap<String, SourceLod>,
}
impl HlodAssetDigests {
    /// 原共享摘要owner的小字段/字符串逻辑容量，Arc克隆不重复计费。
    #[cfg(feature = "wgpu-backend")]
    pub(crate) fn retained_bytes(&self) -> u64 {
        let meshes =
            self.meshes.capacity() as u64 * std::mem::size_of::<(String, SourceMesh)>() as u64;
        let textures =
            self.textures.capacity() as u64 * std::mem::size_of::<(String, [u8; 32])>() as u64;
        let lods = self.lods.capacity() as u64 * std::mem::size_of::<(String, SourceLod)>() as u64;
        let mesh_dynamic = self
            .meshes
            .iter()
            .map(|(k, m)| {
                k.capacity() as u64
                    + m.slots.capacity() as u64 * std::mem::size_of::<SourceSlot>() as u64
                    + m.slots
                        .iter()
                        .filter_map(|s| s.default_material.as_ref())
                        .map(|s| s.capacity() as u64)
                        .sum::<u64>()
            })
            .sum::<u64>();
        let lod_dynamic = self
            .lods
            .iter()
            .map(|(k, l)| {
                k.capacity() as u64
                    + l.levels.capacity() as u64 * std::mem::size_of::<String>() as u64
                    + l.levels.iter().map(|s| s.capacity() as u64).sum::<u64>()
            })
            .sum::<u64>();
        [
            meshes,
            textures,
            lods,
            mesh_dynamic,
            lod_dynamic,
            self.textures.keys().map(|s| s.capacity() as u64).sum(),
        ]
        .into_iter()
        .fold(0, u64::saturating_add)
    }
    #[cfg(any(feature = "wgpu-backend", test))]
    pub(crate) fn new(
        assets: &RenderAssetSnapshot,
        materials: &CompiledMaterialLibrary,
        limit: u64,
    ) -> Result<Self, CanvasHlodError> {
        let empty = CanvasSceneSnapshot::<f32>::default();
        super::context::preflight(&empty, assets, limit)?;
        let mut context = SourceContext::new(&empty, assets, materials, limit)?;
        let mut result = Self {
            meshes: super::context::reserved(assets.meshes.len())?,
            textures: super::context::reserved(assets.textures.len())?,
            lods: super::context::reserved(assets.mesh_lods.len())?,
        };
        let tangent_surface = RenderMaterialSurface {
            anisotropy: Some(Default::default()),
            ..Default::default()
        };
        let tangent_textures = RenderMaterialTextures::default();
        for mesh in &assets.meshes {
            let digest = if mesh.animation.is_none() {
                Some(context.mesh_digest(&mesh.key)?)
            } else {
                None
            };
            let mut slots = Vec::new();
            slots
                .try_reserve_exact(mesh.submeshes.len())
                .map_err(|_| CanvasHlodError::AllocationFailed("来源材质槽摘要"))?;
            for slot in &mesh.submeshes {
                slots.push(SourceSlot {
                    material_slot: slot.material_slot as usize,
                    default_material: slot.default_material.as_deref().map(owned).transpose()?,
                    uv1: slot.uv1_available,
                    tangent_valid: tangent_surface
                        .validate_anisotropy_geometry(&tangent_textures, mesh, slot)
                        .is_ok(),
                });
            }
            result
                .meshes
                .insert(owned(&mesh.key)?, SourceMesh { digest, slots });
        }
        for texture in &assets.textures {
            result
                .textures
                .insert(owned(&texture.key)?, context.texture_digest(&texture.key)?);
        }
        for chain in &assets.mesh_lods {
            let mut levels = Vec::new();
            levels
                .try_reserve_exact(chain.levels.len())
                .map_err(|_| CanvasHlodError::AllocationFailed("来源LOD摘要"))?;
            for level in &chain.levels {
                levels.push(owned(&level.mesh_key)?);
            }
            result.lods.insert(
                owned(&chain.base_mesh_key)?,
                SourceLod {
                    digest: context.digest(chain)?,
                    levels,
                },
            );
        }
        Ok(result)
    }
}
/// 更新一个已知来源对象的小字段；所有大载荷由同冷版digest借入。
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) fn cached_object_digest<C: Copy + Into<f64>>(
    object: &CanvasSceneObject<C>,
    assets: &RenderAssetSnapshot,
    materials: &CompiledMaterialLibrary,
    cache: &HlodAssetDigests,
    limit: u64,
) -> Result<[u8; 32], CanvasHlodError> {
    let mut context =
        SourceContext::cached(std::iter::once(object), assets, materials, cache, limit)?;
    context.object_digest(&object.id)
}
#[cfg(any(feature = "wgpu-backend", test))]
pub(super) fn owned(text: &str) -> Result<String, CanvasHlodError> {
    let mut result = String::new();
    result
        .try_reserve_exact(text.len())
        .map_err(|_| CanvasHlodError::AllocationFailed("来源键"))?;
    result.push_str(text);
    Ok(result)
}
pub(super) fn validate_cached_slot(
    object: &CanvasSceneObject<impl Copy + Into<f64>>,
    slot: &SourceSlot,
    materials: &CompiledMaterialLibrary,
) -> Result<(), CanvasHlodError> {
    let selected = object
        .material
        .selected_key(slot.material_slot, slot.default_material.as_deref());
    let material = selected.and_then(|k| materials.get(k));
    let surface = material.map_or(&object.material.inline_surface, |m| &m.surface);
    let textures = material.map_or(&object.material.inline_textures, |m| &m.textures);
    if (surface.anisotropy.is_some() || textures.anisotropy.is_some())
        && textures.normal.is_none()
        && !slot.tangent_valid
    {
        return Err(invalid(&object.id, "缓存源没有有效各向异性切线框架"));
    }
    Ok(())
}
