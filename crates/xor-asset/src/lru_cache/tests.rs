//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_basic_operations() {
    let mut cache = LruCache::new(2);

    assert_eq!(cache.put(1, "a"), None);
    assert_eq!(cache.put(2, "b"), None);
    assert_eq!(cache.get(&1), Some(&"a"));
    assert_eq!(cache.get(&2), Some(&"b"));
    assert_eq!(cache.len(), 2);
}

#[test]
fn test_capacity_limit() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.put(2, "b");
    cache.put(3, "c"); // 应该淘汰1

    assert_eq!(cache.get(&1), None);
    assert_eq!(cache.get(&2), Some(&"b"));
    assert_eq!(cache.get(&3), Some(&"c"));
    assert_eq!(cache.len(), 2);
}

#[test]
fn test_lru_order() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.put(2, "b");
    cache.get(&1); // 访问1，使其成为最近使用
    cache.put(3, "c"); // 应该淘汰2

    assert_eq!(cache.get(&1), Some(&"a"));
    assert_eq!(cache.get(&2), None);
    assert_eq!(cache.get(&3), Some(&"c"));
}

#[test]
fn test_update_existing() {
    let mut cache = LruCache::new(2);

    assert_eq!(cache.put(1, "a"), None);
    assert_eq!(cache.put(1, "b"), Some("a"));
    assert_eq!(cache.get(&1), Some(&"b"));
    assert_eq!(cache.len(), 1);
}

#[test]
fn test_remove() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.put(2, "b");
    assert_eq!(cache.remove(&1), Some("a"));
    assert_eq!(cache.get(&1), None);
    assert_eq!(cache.len(), 1);
}

#[test]
fn test_clear() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.put(2, "b");
    cache.clear();

    assert_eq!(cache.len(), 0);
    assert_eq!(cache.get(&1), None);
    assert_eq!(cache.get(&2), None);
}

#[test]
fn test_contains() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    assert!(cache.contains(&1));
    assert!(!cache.contains(&2));
}

#[test]
fn test_stats() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.put(2, "b");
    cache.get(&1); // hit
    cache.get(&3); // miss
    cache.put(3, "c"); // eviction

    let stats = cache.stats();
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.evictions, 1);
    assert_eq!(stats.size, 2);
}

#[test]
fn test_hit_rate() {
    let mut cache = LruCache::new(2);

    cache.put(1, "a");
    cache.get(&1); // hit
    cache.get(&2); // miss

    assert!((cache.hit_rate() - 0.5).abs() < 0.01);
}

#[test]
fn test_get_mut() {
    let mut cache = LruCache::new(2);

    cache.put(1, String::from("a"));
    if let Some(value) = cache.get_mut(&1) {
        value.push('b');
    }

    assert_eq!(cache.get(&1), Some(&String::from("ab")));
}
