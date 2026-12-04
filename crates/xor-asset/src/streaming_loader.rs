/// 资源流式加载系统
use std::collections::{HashMap, VecDeque};

/// 资源加载优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadPriority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

/// 资源加载请求
#[derive(Debug, Clone)]
pub struct LoadRequest {
    pub asset_id: String,
    pub priority: LoadPriority,
    pub distance: f32,
    pub size_bytes: usize,
}

/// 资源状态
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AssetState {
    Unloaded,
    Loading,
    Loaded,
    Failed,
}

/// 流式加载管理器
pub struct StreamingLoader {
    pub load_queue: VecDeque<LoadRequest>,
    pub loaded_assets: HashMap<String, AssetState>,
    pub asset_sizes: HashMap<String, usize>,
    pub total_memory: usize,
    pub memory_limit: usize,
    pub loading_count: usize,
    pub max_concurrent_loads: usize,
}

impl StreamingLoader {
    pub fn new(memory_limit: usize, max_concurrent_loads: usize) -> Self {
        Self {
            load_queue: VecDeque::new(),
            loaded_assets: HashMap::new(),
            asset_sizes: HashMap::new(),
            total_memory: 0,
            memory_limit,
            loading_count: 0,
            max_concurrent_loads,
        }
    }

    /// 请求加载资源
    pub fn request_load(&mut self, request: LoadRequest) {
        // 检查是否已加载
        if let Some(&state) = self.loaded_assets.get(&request.asset_id) {
            if state == AssetState::Loaded || state == AssetState::Loading {
                return;
            }
        }

        // 按优先级插入队列
        let insert_pos = self
            .load_queue
            .iter()
            .position(|r| r.priority < request.priority)
            .unwrap_or(self.load_queue.len());

        self.load_queue.insert(insert_pos, request);
    }

    /// 处理加载队列
    pub fn process_queue(&mut self) {
        while self.loading_count < self.max_concurrent_loads {
            if let Some(request) = self.load_queue.pop_front() {
                self.start_load(&request);
            } else {
                break;
            }
        }
    }

    /// 开始加载资源
    fn start_load(&mut self, request: &LoadRequest) {
        // 检查内存限制
        if self.total_memory + request.size_bytes > self.memory_limit {
            self.evict_assets(request.size_bytes);
        }

        self.loaded_assets
            .insert(request.asset_id.clone(), AssetState::Loading);
        self.loading_count += 1;
    }

    /// 完成加载
    pub fn complete_load(&mut self, asset_id: &str, size_bytes: usize) {
        if let Some(state) = self.loaded_assets.get_mut(asset_id) {
            *state = AssetState::Loaded;
            self.asset_sizes.insert(asset_id.to_string(), size_bytes);
            self.total_memory += size_bytes;
            self.loading_count = self.loading_count.saturating_sub(1);
        }
    }

    /// 卸载资源
    pub fn unload_asset(&mut self, asset_id: &str) {
        if let Some(size) = self.asset_sizes.remove(asset_id) {
            self.total_memory = self.total_memory.saturating_sub(size);
            self.loaded_assets.remove(asset_id);
        }
    }

    /// 驱逐资源
    fn evict_assets(&mut self, required_space: usize) {
        let mut freed = 0;
        let mut to_evict = Vec::new();

        // 收集可驱逐的资源
        for (id, &state) in &self.loaded_assets {
            if state == AssetState::Loaded {
                if let Some(&size) = self.asset_sizes.get(id) {
                    to_evict.push((id.clone(), size));
                    freed += size;
                    if freed >= required_space {
                        break;
                    }
                }
            }
        }

        // 执行驱逐
        for (id, _) in to_evict {
            self.unload_asset(&id);
        }
    }

    /// 获取内存使用率
    pub fn memory_usage_ratio(&self) -> f32 {
        if self.memory_limit == 0 {
            return 0.0;
        }
        self.total_memory as f32 / self.memory_limit as f32
    }

    /// 获取队列长度
    pub fn queue_length(&self) -> usize {
        self.load_queue.len()
    }

    /// 清空队列
    pub fn clear_queue(&mut self) {
        self.load_queue.clear();
    }

    /// 获取已加载资源数
    pub fn loaded_count(&self) -> usize {
        self.loaded_assets
            .values()
            .filter(|&&s| s == AssetState::Loaded)
            .count()
    }
}

/// LRU缓存管理器
pub struct LRUCache<T> {
    pub capacity: usize,
    pub cache: HashMap<String, (T, usize)>, // (value, access_time)
    pub access_counter: usize,
}

impl<T> LRUCache<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            cache: HashMap::new(),
            access_counter: 0,
        }
    }

    /// 获取缓存项
    pub fn get(&mut self, key: &str) -> Option<&T> {
        if let Some((value, access_time)) = self.cache.get_mut(key) {
            self.access_counter += 1;
            *access_time = self.access_counter;
            Some(value)
        } else {
            None
        }
    }

    /// 插入缓存项
    pub fn insert(&mut self, key: String, value: T) {
        if self.cache.len() >= self.capacity && !self.cache.contains_key(&key) {
            self.evict_lru();
        }

        self.access_counter += 1;
        self.cache.insert(key, (value, self.access_counter));
    }

    /// 驱逐最少使用项
    fn evict_lru(&mut self) {
        if let Some((lru_key, _)) = self
            .cache
            .iter()
            .min_by_key(|(_, (_, access_time))| access_time)
            .map(|(k, _)| (k.clone(), ()))
        {
            self.cache.remove(&lru_key);
        }
    }

    /// 移除缓存项
    pub fn remove(&mut self, key: &str) -> Option<T> {
        self.cache.remove(key).map(|(v, _)| v)
    }

    /// 清空缓存
    pub fn clear(&mut self) {
        self.cache.clear();
        self.access_counter = 0;
    }

    /// 获取缓存大小
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// 检查是否为空
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
}

/// 流式加载统计
#[derive(Debug, Clone, Default)]
pub struct StreamingStats {
    pub total_requests: usize,
    pub completed_loads: usize,
    pub failed_loads: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub total_bytes_loaded: usize,
    pub average_load_time: f32,
}

impl StreamingStats {
    pub fn new() -> Self {
        Self::default()
    }

    /// 记录加载完成
    pub fn record_load(&mut self, bytes: usize, time: f32) {
        self.completed_loads += 1;
        self.total_bytes_loaded += bytes;
        self.average_load_time = (self.average_load_time * (self.completed_loads - 1) as f32
            + time)
            / self.completed_loads as f32;
    }

    /// 记录缓存命中
    pub fn record_cache_hit(&mut self) {
        self.cache_hits += 1;
    }

    /// 记录缓存未命中
    pub fn record_cache_miss(&mut self) {
        self.cache_misses += 1;
    }

    /// 获取缓存命中率
    pub fn cache_hit_ratio(&self) -> f32 {
        let total = self.cache_hits + self.cache_misses;
        if total == 0 {
            return 0.0;
        }
        self.cache_hits as f32 / total as f32
    }

    /// 重置统计
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
