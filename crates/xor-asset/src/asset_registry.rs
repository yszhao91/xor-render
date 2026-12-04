// 中文注释：资源注册表

use crate::asset_id::AssetId;
use parking_lot::RwLock;
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// 资源注册表（跟踪所有已加载资源）
#[derive(Clone, Default)]
pub struct AssetRegistry {
    assets: Arc<RwLock<HashMap<AssetId, Arc<dyn Any + Send + Sync>>>>,
}

impl AssetRegistry {
    /// 创建新的资源注册表
    pub fn new() -> Self {
        Self {
            assets: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// 注册资源
    pub fn register<T: Send + Sync + 'static>(&self, id: AssetId, asset: T) {
        self.assets.write().insert(id, Arc::new(asset));
    }

    /// 获取资源；请求类型不匹配时返回 `None`。
    pub fn get<T: Send + Sync + 'static>(&self, id: AssetId) -> Option<Arc<T>> {
        let asset = self.assets.read().get(&id)?.clone();
        Arc::downcast::<T>(asset).ok()
    }

    /// 移除资源
    pub fn remove(&self, id: AssetId) -> bool {
        self.assets.write().remove(&id).is_some()
    }

    /// 检查资源是否存在
    pub fn contains(&self, id: AssetId) -> bool {
        self.assets.read().contains_key(&id)
    }

    /// 获取已注册资源数量
    pub fn len(&self) -> usize {
        self.assets.read().len()
    }

    /// 检查注册表是否为空
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 清空所有资源
    pub fn clear(&self) {
        self.assets.write().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_register_and_contains() {
        let registry = AssetRegistry::new();
        let id = AssetId::new();

        registry.register(id, "test_asset".to_string());
        assert!(registry.contains(id));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            registry.get::<String>(id).expect("typed asset").as_str(),
            "test_asset"
        );
        assert!(registry.get::<u32>(id).is_none());
    }

    #[test]
    fn test_registry_remove() {
        let registry = AssetRegistry::new();
        let id = AssetId::new();

        registry.register(id, "test_asset".to_string());
        assert!(registry.remove(id));
        assert!(!registry.contains(id));
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_registry_clear() {
        let registry = AssetRegistry::new();
        let id1 = AssetId::new();
        let id2 = AssetId::new();

        registry.register(id1, "asset1".to_string());
        registry.register(id2, "asset2".to_string());
        assert_eq!(registry.len(), 2);

        registry.clear();
        assert_eq!(registry.len(), 0);
        assert!(registry.is_empty());
    }
}
