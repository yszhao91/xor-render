//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_memory_block_creation() {
    let block = MemoryBlock::new(1024, 0);
    assert_eq!(block.size, 1024);
    assert_eq!(block.offset, 0);
    assert!(block.is_free);
}

#[test]
fn test_memory_block_allocate() {
    let mut block = MemoryBlock::new(1024, 0);
    block.allocate();
    assert!(!block.is_free);
}

#[test]
fn test_memory_block_free() {
    let mut block = MemoryBlock::new(1024, 0);
    block.allocate();
    block.free();
    assert!(block.is_free);
}

#[test]
fn test_memory_pool_creation() {
    let pool = MemoryPool::new(4096);
    assert_eq!(pool.total_size(), 4096);
    assert_eq!(pool.allocated(), 0);
    assert_eq!(pool.available(), 4096);
}

#[test]
fn test_memory_pool_allocate() {
    let mut pool = MemoryPool::new(4096);
    let offset = pool.allocate(1024);
    assert!(offset.is_some());
    assert_eq!(offset.unwrap(), 0);
    assert_eq!(pool.allocated(), 1024);
    assert_eq!(pool.available(), 3072);
}

#[test]
fn test_memory_pool_free() {
    let mut pool = MemoryPool::new(4096);
    let offset = pool.allocate(1024).unwrap();
    assert!(pool.free(offset));
    assert_eq!(pool.allocated(), 0);
    assert_eq!(pool.available(), 4096);
}

#[test]
fn test_memory_pool_fragmentation() {
    let mut pool = MemoryPool::new(4096);
    pool.allocate(1024);
    pool.allocate(1024);
    let frag = pool.fragmentation();
    assert!((0.0..=1.0).contains(&frag));
}

#[test]
fn test_object_cache_creation() {
    let cache: ObjectCache<String> = ObjectCache::new(10);
    assert_eq!(cache.size(), 0);
}

#[test]
fn test_object_cache_put_get() {
    let mut cache = ObjectCache::new(10);
    cache.put(1, "value1".to_string());
    let value = cache.get(1);
    assert_eq!(value, Some("value1".to_string()));
}

#[test]
fn test_object_cache_miss() {
    let mut cache: ObjectCache<String> = ObjectCache::new(10);
    let value = cache.get(999);
    assert_eq!(value, None);
}

#[test]
fn test_object_cache_eviction() {
    let mut cache = ObjectCache::new(2);
    cache.put(1, "value1".to_string());
    cache.put(2, "value2".to_string());
    cache.put(3, "value3".to_string());

    // 第一个应该被驱逐
    assert_eq!(cache.get(1), None);
    assert_eq!(cache.get(2), Some("value2".to_string()));
    assert_eq!(cache.get(3), Some("value3".to_string()));
}

#[test]
fn test_object_cache_hit_rate() {
    let mut cache = ObjectCache::new(10);
    cache.put(1, "value1".to_string());

    cache.get(1); // hit
    cache.get(2); // miss
    cache.get(1); // hit

    assert_eq!(cache.hit_rate(), 2.0 / 3.0);
}

#[test]
fn test_memory_compressor_compress() {
    let data = vec![1, 1, 1, 2, 2, 3];
    let compressed = MemoryCompressor::compress(&data);
    assert!(!compressed.is_empty());
}

#[test]
fn test_memory_compressor_decompress() {
    let data = vec![1, 1, 1, 2, 2, 3];
    let compressed = MemoryCompressor::compress(&data);
    let decompressed = MemoryCompressor::decompress(&compressed);
    assert_eq!(data, decompressed);
}

#[test]
fn test_memory_compressor_ratio() {
    let data = vec![1, 1, 1, 1, 1, 1, 1, 1];
    let compressed = MemoryCompressor::compress(&data);
    let ratio = MemoryCompressor::compression_ratio(&data, &compressed);
    assert!(ratio < 1.0); // 应该有压缩效果
}

#[test]
fn test_memory_tracker_creation() {
    let tracker = MemoryTracker::new();
    assert_eq!(tracker.total_allocated(), 0);
    assert_eq!(tracker.peak_allocated(), 0);
}

#[test]
fn test_memory_tracker_allocation() {
    let mut tracker = MemoryTracker::new();
    tracker.track_allocation(0x1000, 1024, "test".to_string());
    assert_eq!(tracker.total_allocated(), 1024);
    assert_eq!(tracker.allocation_count(), 1);
}

#[test]
fn test_memory_tracker_deallocation() {
    let mut tracker = MemoryTracker::new();
    tracker.track_allocation(0x1000, 1024, "test".to_string());
    assert!(tracker.track_deallocation(0x1000));
    assert_eq!(tracker.total_allocated(), 0);
}

#[test]
fn test_memory_tracker_peak() {
    let mut tracker = MemoryTracker::new();
    tracker.track_allocation(0x1000, 1024, "test".to_string());
    tracker.track_allocation(0x2000, 2048, "test".to_string());
    tracker.track_deallocation(0x1000);

    assert_eq!(tracker.peak_allocated(), 3072);
    assert_eq!(tracker.total_allocated(), 2048);
}

#[test]
fn test_memory_tracker_by_tag() {
    let mut tracker = MemoryTracker::new();
    tracker.track_allocation(0x1000, 1024, "texture".to_string());
    tracker.track_allocation(0x2000, 2048, "mesh".to_string());
    tracker.track_allocation(0x3000, 512, "texture".to_string());

    let textures = tracker.get_allocations_by_tag("texture");
    assert_eq!(textures.len(), 2);
}
