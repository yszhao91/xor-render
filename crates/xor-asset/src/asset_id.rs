// 中文注释：资源唯一标识符

use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// 资源唯一标识符
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetId(u64);

impl AssetId {
    /// 生成新的唯一ID
    pub fn new() -> Self {
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// 从u64创建ID（用于反序列化）
    pub fn from_u64(id: u64) -> Self {
        Self(id)
    }

    /// 从规范化虚拟路径生成跨进程稳定的资源 ID。
    ///
    /// 路径分隔符和 ASCII 大小写不会改变结果，便于 Windows 与其他平台共享目录索引。
    pub fn from_virtual_path(path: &str) -> Self {
        const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
        const FNV_PRIME: u64 = 1_099_511_628_211;

        let mut hash = FNV_OFFSET;
        for byte in path
            .replace('\\', "/")
            .bytes()
            .map(|byte| byte.to_ascii_lowercase())
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Self(if hash == 0 { 1 } else { hash })
    }

    /// 获取内部u64值
    pub fn as_u64(&self) -> u64 {
        self.0
    }

    /// 空ID（用于表示无效引用）
    pub const INVALID: Self = Self(0);

    /// 检查是否为有效ID
    pub fn is_valid(&self) -> bool {
        self.0 != 0
    }
}

impl Default for AssetId {
    fn default() -> Self {
        Self::INVALID
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AssetId({})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_id_unique() {
        let id1 = AssetId::new();
        let id2 = AssetId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_asset_id_invalid() {
        let invalid = AssetId::INVALID;
        assert!(!invalid.is_valid());
        assert_eq!(invalid.as_u64(), 0);
    }

    #[test]
    fn test_asset_id_from_u64() {
        let id = AssetId::from_u64(42);
        assert_eq!(id.as_u64(), 42);
        assert!(id.is_valid());
    }

    #[test]
    fn test_asset_id_default() {
        let id: AssetId = Default::default();
        assert!(!id.is_valid());
    }

    #[test]
    fn virtual_path_id_is_stable_across_separator_and_ascii_case() {
        assert_eq!(
            AssetId::from_virtual_path("Assets\\Models\\Hero.GLB"),
            AssetId::from_virtual_path("assets/models/hero.glb")
        );
        assert!(AssetId::from_virtual_path("assets/models/hero.glb").is_valid());
    }
}
