//! 有界借用索引和共享载荷摘要缓存；只为一次冷操作存在。
use super::{invalid, map_hash, CanonicalHash};
use crate::canvas_scene::{CanvasHlodError, CanvasSceneObject, CanvasSceneSnapshot};
use crate::production::{
    CompiledMaterialLibrary, RenderAssetSnapshot, RenderMeshAsset, RenderTextureAsset,
};
use std::collections::HashMap;

pub(super) struct SourceContext<'a, Coordinate> {
    pub(super) objects: HashMap<&'a str, &'a CanvasSceneObject<Coordinate>>,
    pub(super) assets: &'a RenderAssetSnapshot,
    pub(super) meshes: HashMap<&'a str, &'a RenderMeshAsset>,
    pub(super) textures: HashMap<&'a str, &'a RenderTextureAsset>,
    pub(super) materials: &'a CompiledMaterialLibrary,
    pub(super) mesh_hashes: HashMap<&'a str, [u8; 32]>,
    pub(super) texture_hashes: HashMap<&'a str, [u8; 32]>,
    pub(super) material_hashes: HashMap<&'a str, [u8; 32]>,
    pub(super) cache: Option<&'a super::cache::HlodAssetDigests>,
    pub(super) used: u64,
    pub(super) limit: u64,
}

impl<'a, C: Copy + Into<f64>> SourceContext<'a, C> {
    pub(super) fn new(
        scene: &'a CanvasSceneSnapshot<C>,
        assets: &'a RenderAssetSnapshot,
        materials: &'a CompiledMaterialLibrary,
        limit: u64,
    ) -> Result<Self, CanvasHlodError> {
        if !materials.issues().is_empty() {
            return Err(invalid("材质目录", "继承或身份无效"));
        }
        let mut objects = reserved(scene.objects.len())?;
        let mut meshes = reserved(assets.meshes.len())?;
        let mut textures = reserved(assets.textures.len())?;
        for object in &scene.objects {
            if object.id.is_empty() || objects.insert(object.id.as_str(), object).is_some() {
                return Err(invalid(&object.id, "对象身份为空或重复"));
            }
        }
        for mesh in &assets.meshes {
            if meshes.insert(mesh.key.as_str(), mesh).is_some() {
                return Err(invalid(&mesh.key, "网格身份重复"));
            }
        }
        for texture in &assets.textures {
            if textures.insert(texture.key.as_str(), texture).is_some() {
                return Err(invalid(&texture.key, "纹理身份重复"));
            }
        }
        Ok(Self {
            objects,
            assets,
            meshes,
            textures,
            materials,
            mesh_hashes: reserved(assets.meshes.len())?,
            texture_hashes: reserved(assets.textures.len())?,
            material_hashes: reserved(materials.len())?,
            cache: None,
            used: 0,
            limit,
        })
    }
    #[cfg(any(feature = "wgpu-backend", test))]
    pub(super) fn cached(
        objects: impl ExactSizeIterator<Item = &'a CanvasSceneObject<C>>,
        assets: &'a RenderAssetSnapshot,
        materials: &'a CompiledMaterialLibrary,
        cache: &'a super::cache::HlodAssetDigests,
        limit: u64,
    ) -> Result<Self, CanvasHlodError> {
        let mut index = reserved(objects.len())?;
        for object in objects {
            index.insert(object.id.as_str(), object);
        }
        Ok(Self {
            objects: index,
            assets,
            meshes: HashMap::new(),
            textures: HashMap::new(),
            materials,
            mesh_hashes: HashMap::new(),
            texture_hashes: HashMap::new(),
            material_hashes: HashMap::new(),
            cache: Some(cache),
            used: 0,
            limit,
        })
    }
    pub(super) fn digest<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<[u8; 32], CanvasHlodError> {
        let mut hash = CanonicalHash::new(&mut self.used, self.limit);
        hash.value(value).map_err(map_hash)?;
        Ok(hash.finish())
    }
}
pub(super) fn reserved<K: Eq + std::hash::Hash, V>(
    len: usize,
) -> Result<HashMap<K, V>, CanvasHlodError> {
    let mut map = HashMap::new();
    map.try_reserve(len)
        .map_err(|_| CanvasHlodError::AllocationFailed("借用来源索引"))?;
    Ok(map)
}

pub(super) fn preflight<C>(
    scene: &CanvasSceneSnapshot<C>,
    assets: &RenderAssetSnapshot,
    limit: u64,
) -> Result<(), CanvasHlodError> {
    // 现继承编译器会复制小目录，不复制共享像素/顶点；提前限制该工作域。
    let counts = [
        scene.objects.len(),
        scene.hlod_groups.len(),
        assets.meshes.len(),
        assets.textures.len(),
        assets.materials.len(),
        assets.material_instances.len(),
    ];
    let entries = counts
        .into_iter()
        .try_fold(0u64, |n, v| n.checked_add(v as u64))
        .unwrap_or(u64::MAX);
    let strings = scene
        .objects
        .iter()
        .map(|o| o.id.len())
        .chain(assets.meshes.iter().map(|a| a.key.len()))
        .chain(assets.textures.iter().map(|a| a.key.len()))
        .chain(assets.materials.iter().map(|a| a.key.len() + a.label.len()))
        .chain(
            assets
                .material_instances
                .iter()
                .map(|a| a.key.len() + a.label.len() + a.parent.len()),
        )
        .try_fold(0u64, |n, v| n.checked_add(v as u64))
        .unwrap_or(u64::MAX);
    let required = entries
        .checked_mul(2048)
        .and_then(|v| v.checked_add(strings.checked_mul(4)?))
        .unwrap_or(u64::MAX);
    if required > limit {
        return Err(CanvasHlodError::CapacityExceeded {
            resource: "冷来源目录准备",
            required,
            limit,
        });
    }
    Ok(())
}
