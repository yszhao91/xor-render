//! 无Device的全活收费：联合失败、别名最后owner、树独立替换和低额度种子。
use super::*;

const SIZES: [u64; 6] = [16, 1536, 32, 64, 40, 4096];
const DIRECTORY: u64 = 5784;

#[test]
fn visibility_joint_admission_rejects_total_and_dropped_plan_refunds_every_part() {
    let (budget, params) = ResourceBudget::with_initial(4096 + DIRECTORY + 31, 4096);
    assert!(matches!(
        VisibilityLeases::reserve(&budget, SIZES, Some(32)),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes, reserved_bytes: 4096, max_bytes,
            ..
        }) if requested_bytes == DIRECTORY + 32 && max_bytes == 4096 + DIRECTORY + 31
    ));
    assert_eq!(budget.used_bytes(), 4096);
    let plan = VisibilityLeases::reserve(&budget, SIZES, None).unwrap();
    assert_eq!(plan.directory.bases.bytes(), 4096);
    assert_eq!(budget.used_bytes(), 4096 + DIRECTORY);
    drop(plan);
    assert_eq!(budget.used_bytes(), 4096);
    drop(params);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn visibility_directory_allocations_are_independent_and_last_alias_refunds_exactly() {
    let (budget, params) = ResourceBudget::with_initial(u64::MAX, 4096);
    let plan = VisibilityLeases::reserve(&budget, SIZES, Some(100)).unwrap();
    let bases_owner = plan.directory.bases.clone();
    let tree_owner = plan.hierarchy.as_ref().unwrap().clone();
    assert!(!bases_owner.same_allocation(&tree_owner));
    drop(plan);
    assert_eq!(budget.used_bytes(), 4096 + 4096 + 100);
    let last_tree = tree_owner.clone();
    drop(tree_owner);
    assert_eq!(budget.used_bytes(), 4096 + 4096 + 100);
    drop(last_tree);
    assert_eq!(budget.used_bytes(), 4096 + 4096);
    drop(bases_owner);
    drop(params);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn visibility_spatial_rebuild_admits_only_new_tree_while_old_tree_remains_charged() {
    let (budget, params) = ResourceBudget::with_initial(4096 + DIRECTORY + 200, 4096);
    let mut plan = VisibilityLeases::reserve(&budget, SIZES, Some(100)).unwrap();
    let old_host = plan.hierarchy.as_ref().unwrap().clone();
    let new_tree = reserve_tree(&budget, 100).unwrap();
    plan.hierarchy = Some(new_tree);
    assert_eq!(budget.used_bytes(), 4096 + DIRECTORY + 200);
    assert!(reserve_tree(&budget, 1).is_err());
    drop(old_host);
    assert_eq!(budget.used_bytes(), 4096 + DIRECTORY + 100);
    drop(plan);
    drop(params);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn visibility_tiny_budget_and_capacity_overflow_never_increase_user_limit() {
    let (budget, _params) = ResourceBudget::with_initial(4095, 4096);
    assert!(matches!(
        reserve_tree(&budget, 0),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 0,
            reserved_bytes: 4096,
            max_bytes: 4095,
            ..
        })
    ));
    assert_eq!(budget.limit_bytes(), 4095);
    assert_eq!(budget.used_bytes(), 4096);
    let (budget, _params) = ResourceBudget::with_initial(u64::MAX, 4096);
    assert!(VisibilityLeases::reserve(&budget, [u64::MAX, 1, 0, 0, 0, 0], None).is_err());
    assert!(reserve_tree(&budget, u64::MAX).is_err());
    assert_eq!(budget.used_bytes(), 4096);
}
