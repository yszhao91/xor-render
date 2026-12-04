use super::{
    ModelLodDirectory, ModelLodDirectoryError as Error, ModelLodDirectoryLimits, ModelLodManifest,
};
use crate::{AssetCatalogSnapshot, AssetId, AssetKind};
use std::collections::{HashMap, HashSet};

/// 每次后台目录刷新只构造一次路径索引；渲染帧不读取文件系统。
pub struct ModelLodPathCatalog {
    models: HashMap<String, (AssetId, AssetKind)>,
}
impl ModelLodPathCatalog {
    /// 基于已扫描快照建立冷路径索引，拒绝冲突身份与歧义路径。
    pub fn new(catalog: &AssetCatalogSnapshot) -> Result<Self, Error> {
        // scanner会从资产列表中移除冲突项；不能只看剩下的首项而吞掉冲突问题。
        if !catalog.issues.is_empty() {
            return Err(Error::AmbiguousCatalog);
        }
        let mut models = HashMap::new();
        let mut ids = HashSet::new();
        for entry in &catalog.assets {
            if !ids.insert(entry.id) {
                return Err(Error::AmbiguousCatalog);
            }
            let key = super::validate::path_key(&entry.virtual_path, usize::MAX)?;
            if models.insert(key, (entry.id, entry.kind)).is_some() {
                return Err(Error::AmbiguousCatalog);
            }
        }
        Ok(Self { models })
    }

    /// 只解析目录内的模型引用；缺失项不虚构资产身份，保留用于基础网格回退。
    pub fn resolve(
        &self,
        manifest: ModelLodManifest,
        limits: ModelLodDirectoryLimits,
    ) -> Result<ModelLodDirectory, Error> {
        manifest.validate(limits)?;
        let resolve = |path: &str| -> Result<Option<AssetId>, Error> {
            let key = super::validate::path_key(path, limits.max_path_bytes)?;
            if !key.ends_with(".gltf") && !key.ends_with(".glb") {
                return Err(Error::UnsupportedModel);
            }
            match self.models.get(&key) {
                Some((id, AssetKind::Model)) => Ok(Some(*id)),
                Some(_) => Err(Error::UnsupportedModel),
                None => Ok(None),
            }
        };
        let base_asset = resolve(&manifest.base.model_path)?;
        let level_assets = manifest
            .levels
            .iter()
            .map(|level| resolve(&level.model_path))
            .collect::<Result<_, _>>()?;
        Ok(ModelLodDirectory {
            manifest,
            base_asset,
            level_assets,
        })
    }
}
