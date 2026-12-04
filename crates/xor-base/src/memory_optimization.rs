/// 内存优化系统
///
/// 提供内存池、对象缓存、压缩和追踪功能
use std::collections::{HashMap, VecDeque};

/// 内存分配记录
#[derive(Debug, Clone)]
pub struct AllocationRecord {
    pub size: usize,
    pub timestamp: u64,
    pub tag: String,
}

/// 内存追踪器
pub struct MemoryTracker {
    allocations: HashMap<usize, AllocationRecord>,
    total_allocated: usize,
    peak_allocated: usize,
    allocation_count: usize,
    current_time: u64,
}

impl MemoryTracker {
    pub fn new() -> Self {
        Self {
            allocations: HashMap::new(),
            total_allocated: 0,
            peak_allocated: 0,
            allocation_count: 0,
            current_time: 0,
        }
    }

    pub fn track_allocation(&mut self, ptr: usize, size: usize, tag: String) {
        let record = AllocationRecord {
            size,
            timestamp: self.current_time,
            tag,
        };

        self.allocations.insert(ptr, record);
        self.total_allocated += size;
        self.allocation_count += 1;

        if self.total_allocated > self.peak_allocated {
            self.peak_allocated = self.total_allocated;
        }
    }

    pub fn track_deallocation(&mut self, ptr: usize) -> bool {
        if let Some(record) = self.allocations.remove(&ptr) {
            self.total_allocated = self.total_allocated.saturating_sub(record.size);
            true
        } else {
            false
        }
    }

    pub fn advance_time(&mut self, delta: u64) {
        self.current_time += delta;
    }

    pub fn total_allocated(&self) -> usize {
        self.total_allocated
    }

    pub fn peak_allocated(&self) -> usize {
        self.peak_allocated
    }

    pub fn allocation_count(&self) -> usize {
        self.allocation_count
    }

    pub fn active_allocations(&self) -> usize {
        self.allocations.len()
    }

    pub fn get_allocations_by_tag(&self, tag: &str) -> Vec<(usize, usize)> {
        self.allocations
            .iter()
            .filter(|(_, record)| record.tag == tag)
            .map(|(ptr, record)| (*ptr, record.size))
            .collect()
    }
}

impl Default for MemoryTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;

#[path = "memory_optimization/pool.rs"]
mod pool;
pub use pool::MemoryBlock;
pub use pool::MemoryPool;
#[path = "memory_optimization/cache.rs"]
mod cache;
pub use cache::MemoryCompressor;
pub use cache::ObjectCache;
