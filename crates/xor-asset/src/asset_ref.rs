// 中文注释：资源弱引用

use crate::asset_id::AssetId;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

/// 资源弱引用（不增加引用计数）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRef<T> {
    id: AssetId,
    #[serde(skip)]
    _phantom: PhantomData<T>,
}

impl<T> AssetRef<T> {
    /// 创建新的资源引用
    pub fn new(id: AssetId) -> Self {
        Self {
            id,
            _phantom: PhantomData,
        }
    }

    /// 获取资源ID
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// 检查引用是否有效
    pub fn is_valid(&self) -> bool {
        self.id.is_valid()
    }

    /// 创建空引用
    pub fn null() -> Self {
        Self::new(AssetId::INVALID)
    }
}

impl<T> Default for AssetRef<T> {
    fn default() -> Self {
        Self::null()
    }
}

impl<T> PartialEq for AssetRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for AssetRef<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_ref_creation() {
        let id = AssetId::new();
        let asset_ref: AssetRef<String> = AssetRef::new(id);
        assert_eq!(asset_ref.id(), id);
        assert!(asset_ref.is_valid());
    }

    #[test]
    fn test_asset_ref_null() {
        let asset_ref: AssetRef<String> = AssetRef::null();
        assert!(!asset_ref.is_valid());
    }

    #[test]
    fn test_asset_ref_equality() {
        let id = AssetId::new();
        let ref1: AssetRef<String> = AssetRef::new(id);
        let ref2: AssetRef<String> = AssetRef::new(id);
        assert_eq!(ref1, ref2);
    }
}
