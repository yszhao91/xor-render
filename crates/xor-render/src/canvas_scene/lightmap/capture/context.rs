//! 有界借用目录与流式规范摘要；不构造整个场景JSON或复制像素/顶点。
use super::super::CanvasLightmapError;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    production::{
        CompiledMaterialLibrary, RenderAssetSnapshot, RenderMeshAsset, RenderMeshLodChain,
        RenderTextureAsset,
    },
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
pub(super) const LIMIT: u64 = 1 << 30;
pub(super) fn error(message: impl Into<String>) -> CanvasLightmapError {
    CanvasLightmapError(message.into())
}
pub(super) fn allocation(e: std::collections::TryReserveError) -> CanvasLightmapError {
    error(e.to_string())
}
pub(super) struct Hash<'a> {
    hash: Sha256,
    used: &'a mut u64,
}
impl<'a> Hash<'a> {
    pub(super) fn new(used: &'a mut u64) -> Self {
        let mut hash = Sha256::new();
        hash.update(b"XOR-STATIC-LIGHTMAP-E-OVER-PI-SOURCE/1\0");
        Self { hash, used }
    }
    pub(super) fn value<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<(), CanvasLightmapError> {
        self.bytes(b"\x1e")?;
        serde_json::to_writer(&mut *self, value).map_err(|e| error(e.to_string()))?;
        self.bytes(b"\x1f")
    }
    pub(super) fn bytes(&mut self, bytes: &[u8]) -> Result<(), CanvasLightmapError> {
        *self.used = self
            .used
            .checked_add(bytes.len() as u64)
            .filter(|v| *v <= LIMIT)
            .ok_or_else(|| error("lightmap静态来源摘要超过原1GiB冷工作域"))?;
        self.hash.update(bytes);
        Ok(())
    }
    pub(super) fn finish(self) -> [u8; 32] {
        self.hash.finalize().into()
    }
}
impl std::io::Write for Hash<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes(bytes)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub(super) struct SourceContext<'a> {
    pub(super) assets: &'a RenderAssetSnapshot,
    pub(super) meshes: BTreeMap<&'a str, &'a RenderMeshAsset>,
    pub(super) textures: BTreeMap<&'a str, &'a RenderTextureAsset>,
    pub(super) lods: BTreeMap<&'a str, &'a RenderMeshLodChain>,
    pub(super) dynamic_meshes: BTreeMap<&'a str, bool>,
    pub(super) materials: CompiledMaterialLibrary,
    pub(super) mesh_hashes: BTreeMap<&'a str, [u8; 32]>,
    pub(super) texture_hashes: BTreeMap<&'a str, [u8; 32]>,
    pub(super) material_hashes: BTreeMap<String, [u8; 32]>,
    pub(super) used: u64,
}
impl<'a> SourceContext<'a> {
    pub(super) fn new<C>(
        scene: &CanvasSceneSnapshot<C>,
        assets: &'a RenderAssetSnapshot,
    ) -> Result<Self, CanvasLightmapError> {
        let counts = [
            scene.objects.len(),
            scene.lights.len(),
            assets.mesh_lods.len(),
            assets.meshes.len(),
            assets.textures.len(),
            assets.materials.len(),
            assets.material_instances.len(),
        ];
        let total = counts
            .into_iter()
            .try_fold(0_u64, |n, v| n.checked_add(v as u64))
            .ok_or_else(|| error("lightmap来源目录计数溢出"))?;
        if counts.iter().any(|v| *v > 100_000) || total.checked_mul(4096).is_none_or(|v| v > LIMIT)
        {
            return Err(error("lightmap冷来源目录超出有界工作域"));
        }
        let mut ids = std::collections::BTreeSet::new();
        for object in &scene.objects {
            if object.id.is_empty() || object.id.len() > 2048 || !ids.insert(object.id.as_str()) {
                return Err(error("lightmap作者对象身份为空/重复/超限"));
            }
        }
        let string_bytes = assets
            .meshes
            .iter()
            .map(|a| a.key.len())
            .chain(assets.textures.iter().map(|a| a.key.len()))
            .chain(
                assets
                    .materials
                    .iter()
                    .flat_map(|a| [a.key.len(), a.label.len()]),
            )
            .chain(
                assets
                    .material_instances
                    .iter()
                    .flat_map(|a| [a.key.len(), a.label.len(), a.parent.len()]),
            )
            .chain(
                assets
                    .materials
                    .iter()
                    .flat_map(|a| a.textures.texture_keys().map(str::len)),
            )
            .chain(
                assets
                    .material_instances
                    .iter()
                    .flat_map(|a| a.overrides.textures.texture_keys().map(str::len)),
            )
            .try_fold(0_u64, |n, v| n.checked_add(v as u64))
            .ok_or_else(|| error("lightmap来源字符串容量溢出"))?;
        let used = total
            .checked_mul(4096)
            .and_then(|n| n.checked_add(string_bytes.checked_mul(8)?))
            .filter(|v| *v <= LIMIT)
            .ok_or_else(|| error("lightmap借用目录准备超过原额度"))?;
        let mut lods = BTreeMap::new();
        let lod_count = assets
            .mesh_lods
            .iter()
            .try_fold(0_u64, |n, c| n.checked_add(c.levels.len() as u64))
            .ok_or_else(|| error("lightmap LOD目录溢出"))?;
        if lod_count > 100_000 {
            return Err(error("lightmap LOD引用超过原100k冷目录"));
        }
        for chain in &assets.mesh_lods {
            chain.validate().map_err(|e| error(e.to_string()))?;
            if lods.insert(chain.base_mesh_key.as_str(), chain).is_some() {
                return Err(error("lightmap LOD基键重复"));
            }
        }
        let used = used
            .checked_add(
                lod_count
                    .checked_mul(4096)
                    .ok_or_else(|| error("LOD工作溢出"))?,
            )
            .filter(|v| *v <= LIMIT)
            .ok_or_else(|| error("lightmap LOD冷工作超额"))?;
        let mut meshes = BTreeMap::new();
        let mut textures = BTreeMap::new();
        for mesh in &assets.meshes {
            if meshes.insert(mesh.key.as_str(), mesh).is_some() {
                return Err(error("lightmap模型键重复"));
            }
        }
        for texture in &assets.textures {
            if textures.insert(texture.key.as_str(), texture).is_some() {
                return Err(error("lightmap纹理键重复"));
            }
        }
        let materials = CompiledMaterialLibrary::compile(assets);
        if !materials.issues().is_empty() {
            return Err(error("lightmap材质继承无效"));
        }
        Ok(Self {
            assets,
            meshes,
            textures,
            materials,
            lods,
            dynamic_meshes: BTreeMap::new(),
            mesh_hashes: BTreeMap::new(),
            texture_hashes: BTreeMap::new(),
            material_hashes: BTreeMap::new(),
            used,
        })
    }
    pub(super) fn digest<T: serde::Serialize + ?Sized>(
        &mut self,
        value: &T,
    ) -> Result<[u8; 32], CanvasLightmapError> {
        let mut hash = Hash::new(&mut self.used);
        hash.value(value)?;
        Ok(hash.finish())
    }
}
