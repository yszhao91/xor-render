//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[derive(Debug, Clone, PartialEq)]
struct TestData {
    value: i32,
}

#[test]
fn test_cache_creation() {
    let cache = AssetCache::new(1024);
    let stats = cache.stats();
    assert_eq!(stats.entry_count, 0);
    assert_eq!(stats.total_size, 0);
    assert_eq!(stats.max_size, 1024);
}

#[test]
fn test_cache_insert_and_get() {
    let cache = AssetCache::new(1024);
    let asset_id = AssetId::new();
    let data = Arc::new(TestData { value: 42 });

    cache.insert(asset_id, data.clone(), 100, CachePolicy::Permanent);

    let retrieved = cache.get::<TestData>(&asset_id);
    assert!(retrieved.is_some());
    assert_eq!(retrieved.unwrap().value, 42);
}

#[test]
fn test_cache_contains() {
    let cache = AssetCache::new(1024);
    let asset_id = AssetId::new();
    let data = Arc::new(TestData { value: 42 });

    assert!(!cache.contains(&asset_id));

    cache.insert(asset_id, data, 100, CachePolicy::Permanent);

    assert!(cache.contains(&asset_id));
}

#[test]
fn test_cache_remove() {
    let cache = AssetCache::new(1024);
    let asset_id = AssetId::new();
    let data = Arc::new(TestData { value: 42 });

    cache.insert(asset_id, data, 100, CachePolicy::Permanent);
    assert!(cache.contains(&asset_id));

    let removed = cache.remove(&asset_id);
    assert!(removed);
    assert!(!cache.contains(&asset_id));
}

#[test]
fn test_cache_clear() {
    let cache = AssetCache::new(1024);
    let asset_id1 = AssetId::new();
    let asset_id2 = AssetId::new();

    cache.insert(
        asset_id1,
        Arc::new(TestData { value: 1 }),
        100,
        CachePolicy::Permanent,
    );
    cache.insert(
        asset_id2,
        Arc::new(TestData { value: 2 }),
        100,
        CachePolicy::Permanent,
    );

    assert_eq!(cache.stats().entry_count, 2);

    cache.clear();

    assert_eq!(cache.stats().entry_count, 0);
    assert_eq!(cache.stats().total_size, 0);
}

#[test]
fn test_cache_lru_eviction() {
    let cache = AssetCache::new(250); // 只能容纳2个100字节的条目
    let asset_id1 = AssetId::new();
    let asset_id2 = AssetId::new();
    let asset_id3 = AssetId::new();

    // 插入第一个
    cache.insert(
        asset_id1,
        Arc::new(TestData { value: 1 }),
        100,
        CachePolicy::SizeLimited,
    );
    std::thread::sleep(std::time::Duration::from_millis(10));

    // 插入第二个
    cache.insert(
        asset_id2,
        Arc::new(TestData { value: 2 }),
        100,
        CachePolicy::SizeLimited,
    );
    std::thread::sleep(std::time::Duration::from_millis(10));

    // 插入第三个，应该淘汰第一个
    cache.insert(
        asset_id3,
        Arc::new(TestData { value: 3 }),
        100,
        CachePolicy::SizeLimited,
    );

    assert!(!cache.contains(&asset_id1)); // 被淘汰
    assert!(cache.contains(&asset_id2));
    assert!(cache.contains(&asset_id3));
}

#[test]
fn test_cache_permanent_not_evicted() {
    let cache = AssetCache::new(250);
    let asset_id1 = AssetId::new();
    let asset_id2 = AssetId::new();
    let asset_id3 = AssetId::new();

    // 插入永久缓存
    cache.insert(
        asset_id1,
        Arc::new(TestData { value: 1 }),
        100,
        CachePolicy::Permanent,
    );
    std::thread::sleep(std::time::Duration::from_millis(10));

    // 插入普通缓存
    cache.insert(
        asset_id2,
        Arc::new(TestData { value: 2 }),
        100,
        CachePolicy::SizeLimited,
    );
    std::thread::sleep(std::time::Duration::from_millis(10));

    // 插入第三个，应该淘汰第二个而不是第一个
    cache.insert(
        asset_id3,
        Arc::new(TestData { value: 3 }),
        100,
        CachePolicy::SizeLimited,
    );

    assert!(cache.contains(&asset_id1)); // 永久缓存不被淘汰
    assert!(!cache.contains(&asset_id2)); // 被淘汰
    assert!(cache.contains(&asset_id3));
}

#[test]
fn test_cache_stats() {
    let cache = AssetCache::new(1024);
    let asset_id = AssetId::new();

    cache.insert(
        asset_id,
        Arc::new(TestData { value: 42 }),
        100,
        CachePolicy::Permanent,
    );

    let stats = cache.stats();
    assert_eq!(stats.entry_count, 1);
    assert_eq!(stats.total_size, 100);
    assert_eq!(stats.max_size, 1024);
    assert!(stats.usage_ratio() > 0.0 && stats.usage_ratio() < 1.0);
    assert_eq!(stats.remaining_space(), 924);
}

#[test]
fn test_cleanup_unreferenced() {
    let cache = AssetCache::new(1024);
    let asset_id = AssetId::new();
    let data = Arc::new(TestData { value: 42 });

    cache.insert(asset_id, data.clone(), 100, CachePolicy::RefCounted);
    assert!(cache.contains(&asset_id));

    // 数据仍有外部引用，不应被清理
    cache.cleanup_unreferenced();
    assert!(cache.contains(&asset_id));

    // 释放外部引用
    drop(data);

    // 现在应该被清理
    cache.cleanup_unreferenced();
    assert!(!cache.contains(&asset_id));
}
