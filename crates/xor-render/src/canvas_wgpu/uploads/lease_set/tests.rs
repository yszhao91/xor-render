//! 身份、阈值与升级合同；大规模测试只跑候选，不在 debug 执行二次方参考。

use super::state::MAX_CACHED_INDEX_CAPACITY;
use super::{FrameLeaseSet, LeaseIndexCache, Slot, baseline::LinearBaseline, fixtures::Fixture};
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn small_duplicates_and_promotions_do_not_enable_index() {
    let fixture = Fixture::new(33, 1);
    let mut set = FrameLeaseSet::new(None);
    for lease in &fixture.leases[..32] {
        set.retain_read(lease.clone());
    }
    for _ in 0..10 {
        set.retain_read(fixture.leases[31].clone());
    }
    set.retain_copy(fixture.leases[10].clone());
    assert_eq!(set.len(), 32);
    assert!(!set.indexed);
    assert!(set.index.is_none());
    set.retain_read(fixture.leases[32].clone());
    assert!(set.indexed);
    assert_eq!(set.index.as_ref().unwrap().map.len(), 33);
    assert_eq!(
        set.index.as_ref().unwrap().map[&fixture.leases[10].allocation_identity()],
        Slot::Copy(0)
    );
    for lease in &fixture.leases {
        assert_eq!(lease.reference_count(), 2);
    }
}

#[test]
fn indexed_middle_swap_and_all_promotions_keep_reference_order() {
    let fixture = Fixture::new(128, 3);
    for threshold in [0, 16, 32, 64] {
        let mut set = FrameLeaseSet::with_threshold(None, threshold);
        let mut baseline = LinearBaseline::default();
        for lease in &fixture.leases {
            set.retain_read(lease.clone());
            baseline.retain_read(lease.clone());
        }
        let order = [7, 127, 19, 126, 0, 125, 64, 1];
        for index in order.into_iter().chain((0..128).rev()) {
            let lease = &fixture.leases[index];
            set.retain_copy(lease.clone());
            baseline.retain_copy(lease.clone());
            set.retain_read(lease.clone());
            baseline.retain_read(lease.clone());
            assert_eq!(set.len(), 128);
            for (index, lease) in set.reads.iter().enumerate() {
                assert_eq!(
                    set.index.as_ref().unwrap().map[&lease.allocation_identity()],
                    Slot::Read(index)
                );
            }
        }
        let batch = set.take_for_finish();
        let (copies, reads) = baseline.take_for_finish();
        assert!(batch.reads.is_empty() && reads.is_empty());
        for (actual, expected) in batch.copies.iter().zip(&copies) {
            assert!(actual.same_allocation(expected));
        }
        assert_eq!(batch.copies.len(), copies.len());
    }
}

#[test]
fn ten_thousand_unique_and_aliases_hold_one_owner_each() {
    let fixture = Fixture::new(10_000, 4);
    for threshold in [16, 32, 64] {
        let mut set = FrameLeaseSet::with_threshold(None, threshold);
        for lease in &fixture.leases {
            set.retain_read(lease.clone());
        }
        for lease in fixture.leases.iter().rev().cycle().take(20_000) {
            set.retain_read(lease.clone());
        }
        assert_eq!(set.len(), 10_000);
        assert_eq!(set.index.as_ref().unwrap().map.len(), 10_000);
        for lease in &fixture.leases {
            assert_eq!(lease.reference_count(), 2);
        }
        let batch = set.take_for_finish();
        fixture.verify(&batch.reads, &(0..10_000).collect::<Vec<_>>());
        assert!(batch.copies.is_empty());
        assert!(batch.cache.as_ref().unwrap().map.is_empty());
    }
}

#[test]
fn cross_domain_identical_seed_ids_do_not_merge() {
    let (a, first) = ResourceBudget::with_initial(100, 64);
    let (b, second) = ResourceBudget::with_initial(100, 64);
    assert_eq!(first.id(), second.id());
    let mut set = FrameLeaseSet::with_threshold(None, 0);
    set.retain_read(first.clone());
    set.retain_read(second.clone());
    set.retain_copy(first.clone());
    set.retain_copy(first.clone());
    assert_eq!(set.len(), 2);
    let batch = set.take_for_finish();
    assert_eq!(batch.copies.len(), 1);
    assert_eq!(batch.reads.len(), 1);
    drop(first);
    drop(second);
    drop(set);
    drop(batch.cache);
    assert_eq!((a.used_bytes(), b.used_bytes()), (64, 64));
    drop(batch.copies);
    assert_eq!((a.used_bytes(), b.used_bytes()), (0, 64));
    drop(batch.reads);
    assert_eq!(b.used_bytes(), 0);
}

#[test]
fn finish_second_finish_and_reuse_have_no_stale_keys() {
    let fixture = Fixture::new(40, 1);
    let mut set = FrameLeaseSet::new(None);
    for lease in &fixture.leases {
        set.retain_read(lease.clone());
    }
    let mut batch = set.take_for_finish();
    assert!(!set.indexed && set.index.is_none());
    let second = set.take_for_finish();
    assert!(second.copies.is_empty() && second.reads.is_empty());
    let capacity = batch.cache.as_ref().unwrap().map.capacity();
    assert!(capacity >= 40);
    let mut next = FrameLeaseSet::new(batch.cache.take());
    next.retain_copy(fixture.leases[39].clone());
    assert!(!next.indexed && next.index.as_ref().unwrap().map.is_empty());
    assert_eq!(next.index_capacity(), capacity);
    let next_batch = next.take_for_finish();
    assert_eq!(next_batch.copies.len(), 1);
    assert!(next_batch.reads.is_empty());
    assert_eq!(fixture.leases[39].reference_count(), 3);
    drop(batch);
    drop(next_batch);
    assert_eq!(fixture.leases[39].reference_count(), 1);
}

#[test]
fn oversized_empty_cache_is_discarded_without_affecting_owners() {
    let mut cache = LeaseIndexCache::default();
    cache.map.reserve(MAX_CACHED_INDEX_CAPACITY + 1);
    assert!(cache.map.capacity() > MAX_CACHED_INDEX_CAPACITY);
    let mut set = FrameLeaseSet::new(Some(cache));
    let batch = set.take_for_finish();
    assert!(batch.cache.is_none());
    assert!(batch.copies.is_empty() && batch.reads.is_empty());
}

#[test]
fn direct_drop_without_finish_refunds_indexed_owners() {
    let mut fixture = Fixture::new(100, 2);
    let mut set = FrameLeaseSet::new(None);
    for lease in std::mem::take(&mut fixture.leases) {
        set.retain_read(lease);
    }
    assert!(set.indexed);
    assert!(fixture.used_bytes() > 0);
    drop(set);
    assert_eq!(fixture.used_bytes(), 0);
}

#[test]
fn independent_event_oracle_covers_empty_small_transition_and_mixed_domains() {
    use super::workloads::{Kind, Workload};
    for size in [0, 1, 16, 32, 33, 64] {
        for kind in [
            Kind::Read,
            Kind::Copy,
            Kind::Mixed,
            Kind::Aliases,
            Kind::UpgradeForward,
            Kind::UpgradeReverse,
            Kind::UpgradeShuffle,
            Kind::CrossDomain,
        ] {
            let workload = Workload::new(kind, size);
            for threshold in [16, 32, 64] {
                let mut set = FrameLeaseSet::with_threshold(None, threshold);
                for event in &workload.events {
                    let lease = workload.fixture.leases[event.source].clone();
                    if event.copy {
                        set.retain_copy(lease);
                    } else {
                        set.retain_read(lease);
                    }
                }
                assert_eq!(set.indexed, size > threshold);
                let batch = set.take_for_finish();
                workload
                    .fixture
                    .verify(&batch.copies, &workload.expected_copies);
                workload
                    .fixture
                    .verify(&batch.reads, &workload.expected_reads);
                drop(batch);
                for lease in &workload.fixture.leases {
                    assert_eq!(lease.reference_count(), 1);
                }
            }
        }
    }
}
