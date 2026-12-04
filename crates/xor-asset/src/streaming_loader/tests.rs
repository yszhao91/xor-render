//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_streaming_loader_creation() {
    let loader = StreamingLoader::new(1024 * 1024, 4);
    assert_eq!(loader.memory_limit, 1024 * 1024);
    assert_eq!(loader.max_concurrent_loads, 4);
}

#[test]
fn test_request_load() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);
    let request = LoadRequest {
        asset_id: "test.png".to_string(),
        priority: LoadPriority::Normal,
        distance: 10.0,
        size_bytes: 1024,
    };
    loader.request_load(request);
    assert_eq!(loader.queue_length(), 1);
}

#[test]
fn test_priority_queue() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);

    loader.request_load(LoadRequest {
        asset_id: "low.png".to_string(),
        priority: LoadPriority::Low,
        distance: 10.0,
        size_bytes: 1024,
    });

    loader.request_load(LoadRequest {
        asset_id: "high.png".to_string(),
        priority: LoadPriority::High,
        distance: 10.0,
        size_bytes: 1024,
    });

    assert_eq!(loader.load_queue[0].asset_id, "high.png");
}

#[test]
fn test_complete_load() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);
    loader
        .loaded_assets
        .insert("test.png".to_string(), AssetState::Loading);
    loader.loading_count = 1;

    loader.complete_load("test.png", 1024);

    assert_eq!(
        loader.loaded_assets.get("test.png"),
        Some(&AssetState::Loaded)
    );
    assert_eq!(loader.total_memory, 1024);
}

#[test]
fn test_unload_asset() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);
    loader
        .loaded_assets
        .insert("test.png".to_string(), AssetState::Loaded);
    loader.asset_sizes.insert("test.png".to_string(), 1024);
    loader.total_memory = 1024;

    loader.unload_asset("test.png");

    assert_eq!(loader.total_memory, 0);
    assert!(!loader.loaded_assets.contains_key("test.png"));
}

#[test]
fn test_memory_usage_ratio() {
    let mut loader = StreamingLoader::new(1024, 4);
    loader.total_memory = 512;
    assert_eq!(loader.memory_usage_ratio(), 0.5);
}

#[test]
fn test_lru_cache() {
    let mut cache = LRUCache::new(2);
    cache.insert("a".to_string(), 1);
    cache.insert("b".to_string(), 2);

    assert_eq!(cache.get("a"), Some(&1));
    assert_eq!(cache.len(), 2);
}

#[test]
fn test_lru_eviction() {
    let mut cache = LRUCache::new(2);
    cache.insert("a".to_string(), 1);
    cache.insert("b".to_string(), 2);
    cache.insert("c".to_string(), 3); // 应该驱逐 "a"

    assert_eq!(cache.get("a"), None);
    assert_eq!(cache.get("c"), Some(&3));
}

#[test]
fn test_streaming_stats() {
    let mut stats = StreamingStats::new();
    stats.record_load(1024, 0.1);
    stats.record_cache_hit();
    stats.record_cache_miss();

    assert_eq!(stats.completed_loads, 1);
    assert_eq!(stats.cache_hit_ratio(), 0.5);
}

#[test]
fn test_clear_queue() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);
    loader.request_load(LoadRequest {
        asset_id: "test.png".to_string(),
        priority: LoadPriority::Normal,
        distance: 10.0,
        size_bytes: 1024,
    });

    loader.clear_queue();
    assert_eq!(loader.queue_length(), 0);
}

#[test]
fn test_loaded_count() {
    let mut loader = StreamingLoader::new(1024 * 1024, 4);
    loader
        .loaded_assets
        .insert("a.png".to_string(), AssetState::Loaded);
    loader
        .loaded_assets
        .insert("b.png".to_string(), AssetState::Loading);

    assert_eq!(loader.loaded_count(), 1);
}
