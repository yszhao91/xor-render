// 中文注释：资源强引用句柄

use crate::asset_id::AssetId;
use std::marker::PhantomData;
use std::sync::Arc;

/// 资源强引用句柄（增加引用计数）
#[derive(Debug, Clone)]
pub struct AssetHandle<T> {
    id: AssetId,
    _ref_count: Arc<()>,
    _phantom: PhantomData<T>,
}

impl<T> AssetHandle<T> {
    /// 创建新的资源句柄
    pub fn new(id: AssetId) -> Self {
        Self {
            id,
            _ref_count: Arc::new(()),
            _phantom: PhantomData,
        }
    }

    /// 获取资源ID
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// 获取引用计数
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self._ref_count)
    }

    /// 检查句柄是否有效
    pub fn is_valid(&self) -> bool {
        self.id.is_valid()
    }
}

impl<T> PartialEq for AssetHandle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for AssetHandle<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_handle_creation() {
        let id = AssetId::new();
        let handle: AssetHandle<String> = AssetHandle::new(id);
        assert_eq!(handle.id(), id);
        assert!(handle.is_valid());
    }

    #[test]
    fn test_asset_handle_ref_count() {
        let id = AssetId::new();
        let handle1: AssetHandle<String> = AssetHandle::new(id);
        assert_eq!(handle1.ref_count(), 1);

        let handle2 = handle1.clone();
        assert_eq!(handle1.ref_count(), 2);
        assert_eq!(handle2.ref_count(), 2);

        drop(handle2);
        assert_eq!(handle1.ref_count(), 1);
    }

    #[test]
    fn test_asset_handle_equality() {
        let id = AssetId::new();
        let handle1: AssetHandle<String> = AssetHandle::new(id);
        let handle2: AssetHandle<String> = AssetHandle::new(id);
        assert_eq!(handle1, handle2);
    }
}
