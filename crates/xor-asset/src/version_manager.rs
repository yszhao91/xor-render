// 中文注释：资源版本管理系统

use crate::asset_id::AssetId;
use std::collections::HashMap;

/// 资源版本号
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetVersion(u64);

impl AssetVersion {
    /// 创建初始版本（版本 0）
    pub fn initial() -> Self {
        Self(0)
    }

    /// 创建指定版本号
    pub fn new(version: u64) -> Self {
        Self(version)
    }

    /// 获取版本号
    pub fn get(&self) -> u64 {
        self.0
    }

    /// 递增版本号
    pub fn increment(&mut self) {
        self.0 += 1;
    }

    /// 获取下一个版本号
    pub fn next(&self) -> Self {
        Self(self.0 + 1)
    }
}

impl Default for AssetVersion {
    fn default() -> Self {
        Self::initial()
    }
}

impl std::fmt::Display for AssetVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}", self.0)
    }
}

/// 资源版本信息
#[derive(Debug, Clone)]
pub struct AssetVersionInfo {
    /// 资源ID
    pub asset_id: AssetId,
    /// 当前版本号
    pub version: AssetVersion,
    /// 文件修改时间戳（Unix时间戳，秒）
    pub modified_time: u64,
    /// 文件哈希值（用于检测内容变化）
    pub content_hash: Option<String>,
}

impl AssetVersionInfo {
    /// 创建新的版本信息
    pub fn new(asset_id: AssetId) -> Self {
        Self {
            asset_id,
            version: AssetVersion::initial(),
            modified_time: 0,
            content_hash: None,
        }
    }

    /// 更新版本（递增版本号）
    pub fn update(&mut self, modified_time: u64, content_hash: Option<String>) {
        self.version.increment();
        self.modified_time = modified_time;
        self.content_hash = content_hash;
    }

    /// 检查是否需要更新（基于修改时间）
    pub fn needs_update(&self, modified_time: u64) -> bool {
        modified_time > self.modified_time
    }

    /// 检查是否需要更新（基于内容哈希）
    pub fn needs_update_by_hash(&self, content_hash: &str) -> bool {
        match &self.content_hash {
            Some(hash) => hash != content_hash,
            None => true,
        }
    }
}

/// 资源版本管理器
///
/// 用于跟踪资源的版本变化，支持：
/// - 版本号管理
/// - 修改时间跟踪
/// - 内容哈希验证
/// - 版本历史查询
pub struct AssetVersionManager {
    /// 资源版本信息映射
    versions: HashMap<AssetId, AssetVersionInfo>,
}

impl AssetVersionManager {
    /// 创建新的版本管理器
    pub fn new() -> Self {
        Self {
            versions: HashMap::new(),
        }
    }

    /// 注册新资源
    pub fn register(&mut self, asset_id: AssetId) -> AssetVersion {
        let info = AssetVersionInfo::new(asset_id);
        let version = info.version;
        self.versions.insert(asset_id, info);
        version
    }

    /// 从持久导入元数据恢复版本状态。
    pub fn restore(
        &mut self,
        asset_id: AssetId,
        version: AssetVersion,
        modified_time: u64,
        content_hash: Option<String>,
    ) {
        self.versions.insert(
            asset_id,
            AssetVersionInfo {
                asset_id,
                version,
                modified_time,
                content_hash,
            },
        );
    }

    /// 获取资源版本信息
    pub fn get(&self, asset_id: &AssetId) -> Option<&AssetVersionInfo> {
        self.versions.get(asset_id)
    }

    /// 获取资源当前版本号
    pub fn get_version(&self, asset_id: &AssetId) -> Option<AssetVersion> {
        self.versions.get(asset_id).map(|info| info.version)
    }

    /// 更新资源版本
    pub fn update(
        &mut self,
        asset_id: &AssetId,
        modified_time: u64,
        content_hash: Option<String>,
    ) -> Option<AssetVersion> {
        if let Some(info) = self.versions.get_mut(asset_id) {
            info.update(modified_time, content_hash);
            Some(info.version)
        } else {
            None
        }
    }

    /// 检查资源是否需要更新（基于修改时间）
    pub fn needs_update(&self, asset_id: &AssetId, modified_time: u64) -> bool {
        self.versions
            .get(asset_id)
            .map(|info| info.needs_update(modified_time))
            .unwrap_or(true)
    }

    /// 检查资源是否需要更新（基于内容哈希）
    pub fn needs_update_by_hash(&self, asset_id: &AssetId, content_hash: &str) -> bool {
        self.versions
            .get(asset_id)
            .map(|info| info.needs_update_by_hash(content_hash))
            .unwrap_or(true)
    }

    /// 移除资源版本信息
    pub fn remove(&mut self, asset_id: &AssetId) -> Option<AssetVersionInfo> {
        self.versions.remove(asset_id)
    }

    /// 清空所有版本信息
    pub fn clear(&mut self) {
        self.versions.clear();
    }

    /// 获取所有资源的版本信息
    pub fn all_versions(&self) -> impl Iterator<Item = (&AssetId, &AssetVersionInfo)> {
        self.versions.iter()
    }

    /// 获取资源数量
    pub fn len(&self) -> usize {
        self.versions.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.versions.is_empty()
    }
}

impl Default for AssetVersionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
