//! 容量边界、计划回滚和多版本寿命的CPU合同，不依赖GPU完成时间。
use super::{ResourceBudget, ResourceBudgetError};
use std::sync::{Arc, Barrier};

#[test]
fn exact_limit_rejection_and_plan_drop_preserve_charges() {
    let (budget, seed) = ResourceBudget::with_initial(256, 64);
    let plan = budget.reserve(192).unwrap();
    assert_eq!(budget.used_bytes(), 256);
    assert_eq!(
        budget.reserve(1).unwrap_err(),
        ResourceBudgetError::Capacity {
            required_bytes: 257,
            limit_bytes: 256
        }
    );
    assert_eq!(budget.used_bytes(), 256);
    drop(plan);
    assert_eq!(budget.used_bytes(), 64);
    let retried = budget.reserve(192).unwrap();
    drop(retried);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn reservation_transfers_charges_and_rejects_without_consumption() {
    let (budget, seed) = ResourceBudget::with_initial(256, 64);
    let mut plan = budget.reserve(192).unwrap();
    let mask = plan.lease(128).unwrap();
    assert_eq!(mask.bytes(), 128);
    assert_eq!(plan.remaining_bytes(), 64);
    assert!(matches!(
        plan.lease(65),
        Err(ResourceBudgetError::ReservationExceeded { .. })
    ));
    assert_eq!(plan.remaining_bytes(), 64);
    assert_eq!(budget.used_bytes(), 256);
    drop(plan);
    assert_eq!(budget.used_bytes(), 192);
    drop(mask);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn completed_marker_does_not_retire_journal_or_later_frame_aliases() {
    let (budget, old) = ResourceBudget::with_initial(192, 64);
    let old_journal = old.clone();
    let later_dependency = old.clone();
    let mut plan = budget.reserve(128).unwrap();
    let new = plan.lease(128).unwrap();
    drop(plan);
    drop(old); // 缓存换代，旧资源仍被已完成帧的日志及后继依赖保留。
    assert_eq!(budget.used_bytes(), 192);
    drop(old_journal);
    assert!(budget.reserve(1).is_err());
    drop(later_dependency);
    assert_eq!(budget.used_bytes(), 128);
    drop(budget.reserve(64).unwrap());
    drop(new);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn bootstrap_below_limit_does_not_silently_raise_the_limit() {
    let (budget, seed) = ResourceBudget::with_initial(63, 64);
    assert_eq!(budget.limit_bytes(), 63);
    assert_eq!(budget.used_bytes(), 64);
    assert!(matches!(
        budget.reserve(0),
        Err(ResourceBudgetError::Capacity { .. })
    ));
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn arithmetic_overflow_rejects_without_polluting_live_bytes() {
    let (budget, seed) = ResourceBudget::with_initial(u64::MAX, u64::MAX);
    assert_eq!(
        budget.reserve(1).unwrap_err(),
        ResourceBudgetError::ArithmeticOverflow
    );
    assert_eq!(budget.used_bytes(), u64::MAX);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn allocation_identity_deduplicates_aliases_without_strong_registry() {
    let (budget, seed) = ResourceBudget::with_initial(128, 64);
    let alias = seed.clone();
    assert_eq!(seed.id(), alias.id());
    assert!(seed.same_allocation(&alias));
    let (_, other_domain) = ResourceBudget::with_initial(128, 64);
    assert_eq!(seed.id(), other_domain.id());
    assert!(!seed.same_allocation(&other_domain));
    let weak = Arc::downgrade(&seed.allocation);
    drop(seed);
    assert_eq!(budget.used_bytes(), 64);
    drop(alias);
    assert!(weak.upgrade().is_none());
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn competing_whole_plan_reservations_cannot_both_pass_the_limit() {
    let (budget, _seed) = ResourceBudget::with_initial(192, 64);
    let ready = Arc::new(Barrier::new(2));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let budget = budget.clone();
            let ready = ready.clone();
            std::thread::spawn(move || {
                let result = budget.reserve(128);
                ready.wait(); // 两个结果均仍活着，不能靠提前Drop使第二次准入通过。
                result
            })
        })
        .collect();
    let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(budget.used_bytes(), 192);
    drop(results);
    assert_eq!(budget.used_bytes(), 64);
}

#[test]
fn readonly_identity_matches_allocation_and_ignores_account_changes() {
    use std::collections::HashMap;
    let (budget, seed) = ResourceBudget::with_initial(128, 64);
    let alias = seed.clone();
    let (_, other) = ResourceBudget::with_initial(128, 64);
    let identity = seed.allocation_identity();
    assert_eq!(identity, alias.allocation_identity());
    assert_ne!(identity, other.allocation_identity());
    let mut index = HashMap::new();
    index.insert(identity, 1);
    assert_eq!(seed.reference_count(), 2); // 哈希键不新增 Arc owner。
    let extra = budget.reserve(64).unwrap().lease(64).unwrap();
    assert_eq!(budget.used_bytes(), 128);
    assert_eq!(index[&alias.allocation_identity()], 1);
    drop(extra);
    assert_eq!(index[&seed.allocation_identity()], 1);
    index.clear();
    drop(seed);
    drop(alias);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn hash_collisions_do_not_merge_different_budget_allocations() {
    use std::{
        collections::HashMap,
        hash::{BuildHasherDefault, Hasher},
    };
    #[derive(Default)]
    struct CollisionHasher;
    impl Hasher for CollisionHasher {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, _bytes: &[u8]) {}
    }
    let (_, a) = ResourceBudget::with_initial(64, 64);
    let (_, b) = ResourceBudget::with_initial(64, 64);
    let mut index = HashMap::with_hasher(BuildHasherDefault::<CollisionHasher>::default());
    index.insert(a.allocation_identity(), "a");
    index.insert(b.allocation_identity(), "b");
    assert_eq!(index.len(), 2);
    assert_eq!(index[&a.allocation_identity()], "a");
    assert_eq!(index[&b.allocation_identity()], "b");
    index.clear();
}
