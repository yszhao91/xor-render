//! 整页COW联合准入与取消/旧owner/恢复seed合同；actual页对应GPU专项交叉验证。
use super::*;

#[test]
fn tiny_quota_preserves_real_seed_debt_and_zero_byte_admission_rejects() {
    let (budget, seeds) = ResourceBudget::with_initial_parts(7, [4, 4]);
    assert_eq!(budget.used_bytes(), 8);
    assert!(!seeds[0].same_allocation(&seeds[1]));
    assert!(matches!(
        reserve(&budget, 0),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 0,
            reserved_bytes: 8,
            max_bytes: 7,
            ..
        })
    ));
}

#[test]
fn two_page_batch_mints_individual_allocations_and_abandon_refunds_all() {
    let (budget, _seeds) = ResourceBudget::with_initial_parts(104, [4, 4]);
    let capacities = [24, 12, 48, 12];
    let mut reservation = reserve(&budget, sum(capacities).unwrap()).unwrap();
    let leases = capacities.map(|bytes| reservation.lease(bytes).unwrap());
    assert_eq!(budget.used_bytes(), 104);
    assert_eq!(leases.each_ref().map(|lease| lease.bytes()), capacities);
    assert!(!leases[0].same_allocation(&leases[2]));
    assert!(reserve(&budget, 1).is_err());
    drop((leases, reservation));
    assert_eq!(budget.used_bytes(), 8);
}

#[test]
fn same_actual_page_alias_is_not_a_second_allocation() {
    let (budget, leases) = ResourceBudget::with_initial_parts(76, [64, 12]);
    let old = leases.clone();
    assert!(leases[0].same_allocation(&old[0]));
    drop(reserve(&budget, 0).unwrap());
    assert_eq!(budget.used_bytes(), 76);
    drop(leases);
    assert_eq!(budget.used_bytes(), 76);
    drop(old);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn cow_swap_keeps_old_copy_and_readers_until_last_real_owner() {
    let (budget, old) = ResourceBudget::with_initial_parts(160, [64, 12]);
    let command = old.clone();
    let mut reservation = reserve(&budget, 84).unwrap();
    let current = [
        reservation.lease(64).unwrap(),
        reservation.lease(20).unwrap(),
    ];
    drop(old);
    assert_eq!(budget.used_bytes(), 160);
    assert!(reserve(&budget, 1).is_err());
    drop(command);
    assert_eq!(budget.used_bytes(), 84);
    drop(current);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn recovery_joint_peak_includes_old_pages_new_seed_and_new_cow_page() {
    let (budget, old) = ResourceBudget::with_initial_parts(160, [64, 12]);
    let mut reservation = reserve(&budget, sum([4, 4, 64, 12]).unwrap()).unwrap();
    let seeds = [reservation.lease(4).unwrap(), reservation.lease(4).unwrap()];
    let future = [
        reservation.lease(64).unwrap(),
        reservation.lease(12).unwrap(),
    ];
    assert_eq!(budget.used_bytes(), 160);
    drop(future);
    assert_eq!(budget.used_bytes(), 84);
    drop(seeds);
    assert_eq!(budget.used_bytes(), 76);
    drop(old);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn capacity_overflow_and_rejected_peak_do_not_change_account() {
    let (budget, _seeds) = ResourceBudget::with_initial_parts(64, [4, 4]);
    assert!(sum([u64::MAX, 4]).is_err());
    assert!(reserve(&budget, 57).is_err());
    assert_eq!(budget.used_bytes(), 8);
}
