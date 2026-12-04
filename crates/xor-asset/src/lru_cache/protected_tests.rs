//! 有保护项的淘汰必须复用同一链；独立线性序列作为次序 oracle。
use super::LruCache;
use std::sync::Arc;

#[test]
fn predicate_eviction_matches_independent_sequence_with_reused_slots() {
    let mut cache = LruCache::new(7);
    let mut oracle: Vec<(u8, u32)> = Vec::new(); // 最旧在前，与内部链表实现独立。
    let mut evictions = 0;
    let mut seed = 17_u32;
    for step in 0..1024 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let key = (seed % 13) as u8;
        match (seed >> 16) % 4 {
            0 => {
                let expected = oracle
                    .iter()
                    .position(|(k, _)| *k == key)
                    .map(|index| oracle.remove(index).1);
                if expected.is_none() && oracle.len() == 7 {
                    oracle.remove(0);
                    evictions += 1;
                }
                oracle.push((key, step));
                assert_eq!(cache.put(key, step), expected);
            }
            1 => {
                let expected = oracle.iter().position(|(k, _)| *k == key).map(|index| {
                    let entry = oracle.remove(index);
                    oracle.push(entry);
                    entry.1
                });
                assert_eq!(cache.get(&key).copied(), expected);
            }
            2 => {
                let expected = oracle
                    .iter()
                    .position(|(k, _)| *k == key)
                    .map(|index| oracle.remove(index).1);
                assert_eq!(cache.remove(&key), expected);
            }
            _ => {
                let eligible = |k: &u8, v: &u32| (u32::from(*k) + *v) % 3 == seed % 3;
                let expected = oracle
                    .iter()
                    .position(|(k, v)| eligible(k, v))
                    .map(|index| oracle.remove(index));
                evictions += u64::from(expected.is_some());
                assert_eq!(cache.pop_lru_where(eligible), expected);
            }
        }
        assert_eq!(cache.len(), oracle.len());
        assert_eq!(cache.stats().evictions, evictions);
        for key in 0..13 {
            assert_eq!(cache.contains(&key), oracle.iter().any(|(k, _)| *k == key));
        }
    }
    for expected in oracle {
        assert_eq!(cache.pop_lru_where(|_, _| true), Some(expected));
    }
    assert!(cache.is_empty());
}

#[test]
fn entirely_protected_cache_keeps_order_and_statistics() {
    let mut cache = LruCache::new(3);
    for key in 0..3 {
        cache.put(key, key * 10);
    }
    let _ = cache.get(&0);
    let before = cache.stats();
    let mut visited = Vec::new();
    assert_eq!(
        cache.pop_lru_where(|key, value| {
            visited.push((*key, *value));
            false
        }),
        None
    );
    assert_eq!(visited, [(1, 10), (2, 20), (0, 0)]);
    let after = cache.stats();
    assert_eq!(
        (after.hits, after.misses, after.evictions, after.size),
        (before.hits, before.misses, before.evictions, before.size)
    );
    for entry in visited {
        assert_eq!(cache.pop_lru_where(|_, _| true), Some(entry));
    }
}

#[test]
fn removed_value_has_no_hidden_payload_owner() {
    let value = Arc::new(23);
    let weak = Arc::downgrade(&value);
    let mut cache = LruCache::new(1);
    cache.put("tile", value);
    let removed = cache.pop_lru_where(|_, _| true).unwrap();
    assert_eq!(weak.strong_count(), 1);
    drop(removed);
    assert!(weak.upgrade().is_none());
}
