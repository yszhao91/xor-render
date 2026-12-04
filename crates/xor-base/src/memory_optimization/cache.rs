//! 原所有者的cache职责；复用同一模型和执行合同。
use super::*;

/// 对象缓存
pub struct ObjectCache<T> {
    pub(super) cache: HashMap<u64, T>,
    pub(super) access_order: VecDeque<u64>,
    pub(super) max_size: usize,
    pub(super) hits: usize,
    pub(super) misses: usize,
}

impl<T: Clone> ObjectCache<T> {
    pub fn new(max_size: usize) -> Self {
        Self {
            cache: HashMap::new(),
            access_order: VecDeque::new(),
            max_size,
            hits: 0,
            misses: 0,
        }
    }

    pub fn get(&mut self, key: u64) -> Option<T> {
        if let Some(value) = self.cache.get(&key) {
            self.hits += 1;
            // 更新访问顺序（LRU）
            self.access_order.retain(|&k| k != key);
            self.access_order.push_back(key);
            Some(value.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    pub fn put(&mut self, key: u64, value: T) {
        // 如果缓存已满，移除最久未使用的项
        if self.cache.len() >= self.max_size
            && !self.cache.contains_key(&key)
            && let Some(oldest) = self.access_order.pop_front()
        {
            self.cache.remove(&oldest);
        }

        self.cache.insert(key, value);
        self.access_order.retain(|&k| k != key);
        self.access_order.push_back(key);
    }

    pub fn remove(&mut self, key: u64) -> Option<T> {
        self.access_order.retain(|&k| k != key);
        self.cache.remove(&key)
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.access_order.clear();
    }

    pub fn size(&self) -> usize {
        self.cache.len()
    }

    pub fn hit_rate(&self) -> f32 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f32 / total as f32
        }
    }
}

/// 内存压缩器（简单的RLE压缩）
pub struct MemoryCompressor;

impl MemoryCompressor {
    pub fn compress(data: &[u8]) -> Vec<u8> {
        if data.is_empty() {
            return Vec::new();
        }

        let mut compressed = Vec::new();
        let mut i = 0;

        while i < data.len() {
            let byte = data[i];
            let mut count = 1u8;

            // 计算连续相同字节的数量
            while i + (count as usize) < data.len()
                && data[i + (count as usize)] == byte
                && count < 255
            {
                count += 1;
            }

            compressed.push(count);
            compressed.push(byte);
            i += count as usize;
        }

        compressed
    }

    pub fn decompress(data: &[u8]) -> Vec<u8> {
        if !data.len().is_multiple_of(2) {
            return Vec::new();
        }

        let mut decompressed = Vec::new();

        for chunk in data.chunks(2) {
            let count = chunk[0];
            let byte = chunk[1];
            decompressed.extend(std::iter::repeat_n(byte, count as usize));
        }

        decompressed
    }

    pub fn compression_ratio(original: &[u8], compressed: &[u8]) -> f32 {
        if original.is_empty() {
            return 1.0;
        }
        compressed.len() as f32 / original.len() as f32
    }
}
