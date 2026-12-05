//! 资产管线缓存与依赖查询。
use super::*;

impl ImportPipeline {
    /// 读取已发布ID或推导稳定ID；失败前不发布路径缓存。
    pub(super) fn get_or_create_asset_id(&self, path: &Path) -> AssetId {
        let path_to_asset = self.path_to_asset.lock();
        if let Some(id) = path_to_asset.get(path) {
            *id
        } else {
            AssetId::from_virtual_path(&path.to_string_lossy())
        }
    }

    /// 获取资源的依赖列表
    pub fn get_dependencies(&self, asset_id: &AssetId) -> Vec<AssetId> {
        let dependency_graph = self.dependency_graph.lock();
        dependency_graph
            .get_dependencies(asset_id)
            .map(|deps| deps.iter().copied().collect())
            .unwrap_or_default()
    }

    /// 获取资源的版本
    pub fn get_version(&self, asset_id: &AssetId) -> Option<AssetVersion> {
        let version_manager = self.version_manager.lock();
        version_manager.get_version(asset_id)
    }

    /// 当源文件指纹与持久元数据一致时，返回可复用版本。
    pub fn restored_version_for_source(
        &self,
        asset_id: &AssetId,
        source_path: &Path,
    ) -> Option<AssetVersion> {
        self.restored_proof_version(asset_id, source_path)
    }

    /// 返回稳定依赖快照，不向编辑器暴露可变图实现。
    pub fn dependency_snapshot(&self) -> Vec<AssetDependencyEdge> {
        self.dependency_graph.lock().snapshot()
    }

    /// 删除已移除资源的全部导入状态。
    pub fn forget(&self, asset_id: &AssetId) -> XorResult<()> {
        if let Some(store) = &self.metadata_store {
            store.lock().remove(asset_id)?;
        }
        self.version_manager.lock().remove(asset_id);
        self.dependency_graph.lock().remove_asset(asset_id);
        self.path_to_asset.lock().retain(|_, id| id != asset_id);
        Ok(())
    }

    /// 清除导入缓存
    pub fn clear_cache(&self) -> XorResult<()> {
        if let Some(store) = &self.metadata_store {
            store.lock().clear()?;
        }
        let mut version_manager = self.version_manager.lock();
        version_manager.clear();

        let mut dependency_graph = self.dependency_graph.lock();
        dependency_graph.clear();

        let mut path_to_asset = self.path_to_asset.lock();
        path_to_asset.clear();
        drop(path_to_asset);
        Ok(())
    }
}
