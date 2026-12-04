// 中文注释：资源缓存系统

use crate::asset_id::AssetId;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// 缓存策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePolicy {
    /// 永久缓存（直到手动清除）
    Permanent,
    /// 基于引用计数（无引用时自动清除）
    RefCounted,
    /// 基于大小限制（LRU淘汰）
    SizeLimited,
}

/// 缓存条目
struct CacheEntry {
    /// 资源数据
    data: Arc<dyn Any + Send + Sync>,
    /// 数据大小（字节）
    size: usize,
    /// 最后访问时间
    last_access: web_time::Instant,
    /// 缓存策略
    policy: CachePolicy,
}

/// 资源缓存
///
/// 管理资源的内存缓存，支持：
/// - 多种缓存策略（永久、引用计数、大小限制）
/// - LRU 淘汰算法
/// - 缓存统计信息
/// - 类型安全的资源访问
pub struct AssetCache {
    /// 缓存条目
    entries: Arc<Mutex<HashMap<AssetId, CacheEntry>>>,
    /// 最大缓存大小（字节）
    max_size: usize,
    /// 当前缓存大小（字节）
    current_size: Arc<Mutex<usize>>,
}

impl AssetCache {
    /// 创建新的资源缓存
    ///
    /// # 参数
    /// - `max_size`: 最大缓存大小（字节），0 表示无限制
    pub fn new(max_size: usize) -> Self {
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
            max_size,
            current_size: Arc::new(Mutex::new(0)),
        }
    }

    /// 插入资源到缓存
    ///
    /// # 参数
    /// - `asset_id`: 资源ID
    /// - `data`: 资源数据
    /// - `size`: 数据大小（字节）
    /// - `policy`: 缓存策略
    pub fn insert<T: Any + Send + Sync>(
        &self,
        asset_id: AssetId,
        data: Arc<T>,
        size: usize,
        policy: CachePolicy,
    ) {
        let mut entries = self.entries.lock().unwrap();
        let mut current_size = self.current_size.lock().unwrap();

        // 如果资源已存在，先移除旧的
        if let Some(old_entry) = entries.remove(&asset_id) {
            *current_size -= old_entry.size;
        }

        // 检查是否需要淘汰
        if self.max_size > 0 && *current_size + size > self.max_size {
            self.evict_lru(&mut entries, &mut current_size, size);
        }

        // 插入新条目
        let entry = CacheEntry {
            data,
            size,
            last_access: web_time::Instant::now(),
            policy,
        };

        entries.insert(asset_id, entry);
        *current_size += size;
    }

    /// 获取缓存的资源
    ///
    /// # 参数
    /// - `asset_id`: 资源ID
    ///
    /// # 返回
    /// 资源数据的 Arc 引用，如果不存在或类型不匹配则返回 None
    pub fn get<T: Any + Send + Sync>(&self, asset_id: &AssetId) -> Option<Arc<T>> {
        let mut entries = self.entries.lock().unwrap();

        if let Some(entry) = entries.get_mut(asset_id) {
            // 更新访问时间
            entry.last_access = web_time::Instant::now();

            // 尝试向下转型
            if let Ok(data) = entry.data.clone().downcast::<T>() {
                return Some(data);
            }
        }

        None
    }

    /// 检查资源是否在缓存中
    pub fn contains(&self, asset_id: &AssetId) -> bool {
        let entries = self.entries.lock().unwrap();
        entries.contains_key(asset_id)
    }

    /// 移除资源
    pub fn remove(&self, asset_id: &AssetId) -> bool {
        let mut entries = self.entries.lock().unwrap();
        let mut current_size = self.current_size.lock().unwrap();

        if let Some(entry) = entries.remove(asset_id) {
            *current_size -= entry.size;
            true
        } else {
            false
        }
    }

    /// 清空缓存
    pub fn clear(&self) {
        let mut entries = self.entries.lock().unwrap();
        let mut current_size = self.current_size.lock().unwrap();

        entries.clear();
        *current_size = 0;
    }

    /// 获取缓存统计信息
    pub fn stats(&self) -> CacheStats {
        let entries = self.entries.lock().unwrap();
        let current_size = self.current_size.lock().unwrap();

        CacheStats {
            entry_count: entries.len(),
            total_size: *current_size,
            max_size: self.max_size,
        }
    }

    /// LRU 淘汰算法
    fn evict_lru(
        &self,
        entries: &mut HashMap<AssetId, CacheEntry>,
        current_size: &mut usize,
        needed_size: usize,
    ) {
        // 收集可淘汰的条目（非永久缓存）
        let mut evictable: Vec<(AssetId, web_time::Instant)> = entries
            .iter()
            .filter(|(_, entry)| entry.policy != CachePolicy::Permanent)
            .map(|(id, entry)| (*id, entry.last_access))
            .collect();

        // 按访问时间排序（最早访问的在前）
        evictable.sort_by_key(|(_, time)| *time);

        // 淘汰直到有足够空间
        for (id, _) in evictable {
            if *current_size + needed_size <= self.max_size {
                break;
            }

            if let Some(entry) = entries.remove(&id) {
                *current_size -= entry.size;
            }
        }
    }

    /// 清理引用计数为0的资源
    pub fn cleanup_unreferenced(&self) {
        let mut entries = self.entries.lock().unwrap();
        let mut current_size = self.current_size.lock().unwrap();

        let to_remove: Vec<AssetId> = entries
            .iter()
            .filter(|(_, entry)| {
                entry.policy == CachePolicy::RefCounted && Arc::strong_count(&entry.data) == 1
            })
            .map(|(id, _)| *id)
            .collect();

        for id in to_remove {
            if let Some(entry) = entries.remove(&id) {
                *current_size -= entry.size;
            }
        }
    }
}

impl Default for AssetCache {
    fn default() -> Self {
        // 默认 256MB 缓存
        Self::new(256 * 1024 * 1024)
    }
}

/// 缓存统计信息
#[derive(Debug, Clone)]
pub struct CacheStats {
    /// 缓存条目数量
    pub entry_count: usize,
    /// 当前缓存大小（字节）
    pub total_size: usize,
    /// 最大缓存大小（字节）
    pub max_size: usize,
}

impl CacheStats {
    /// 获取缓存使用率（0.0 - 1.0）
    pub fn usage_ratio(&self) -> f64 {
        if self.max_size == 0 {
            0.0
        } else {
            self.total_size as f64 / self.max_size as f64
        }
    }

    /// 获取剩余空间（字节）
    pub fn remaining_space(&self) -> usize {
        if self.max_size == 0 {
            usize::MAX
        } else {
            self.max_size.saturating_sub(self.total_size)
        }
    }
}

#[cfg(test)]
mod tests;
