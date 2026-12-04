use super::super::reserve_lighting;
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use crate::canvas_wgpu::scene::light_tables::{LightTable, LocalLight};
use bytemuck::Zeroable;

fn table(count: usize) -> LightTablePlan {
    LightTable::plan_initial(&wgpu::Limits::default(), vec![LocalLight::zeroed(); count]).unwrap()
}

fn pending_plan(budget: &ResourceBudget, table: LightTablePlan, bytes: u64) -> LightFramePlan {
    LightFramePlan {
        table: Some(table),
        views: Vec::new(),
        params: Vec::new(),
        depths: Vec::new(),
        worst_case_writes: 0,
        reused_views: Vec::new(),
        reservation: reserve_lighting(budget, bytes).unwrap(),
        recovery_seed_pending: true,
        staging_bytes: 0,
        allocations: None,
        graph: Default::default(),
    }
}

#[test]
fn recovery_seed_and_final_resources_admit_together_and_last_owner_pays() {
    let base = LightPlanningBase::AuthoritativeRebuild;
    let table = table(33);
    let cluster = ClusterPlan::new(&wgpu::Limits::default(), 64, 64, 33, u64::MAX).unwrap();
    // 独立公式：ceil(64/32)^2 × ceil(33/32) × 4 = 32B。
    assert_eq!(cluster.mask_bytes, 2 * 2 * 2 * 4);
    let new_bytes = base.allocation_bytes(4096, Some(&table)).unwrap() + cluster.resident_bytes;
    assert_eq!(new_bytes, 4352);
    let (budget, old) = ResourceBudget::with_initial(8640, 4288);
    let old_reader = old.clone();
    let mut plan = pending_plan(&budget, table, new_bytes);
    assert_eq!(budget.used_bytes(), 8640);
    let seed = plan.take_recovery_seed();
    assert_eq!(seed.bytes(), 64);
    assert_eq!(plan.reservation.remaining_bytes(), 4288);
    let current_table = plan.reservation.lease(4096).unwrap();
    let current_mask = plan.reservation.lease(32).unwrap();
    let current_params = plan.reservation.lease(160).unwrap();
    assert_eq!(plan.reservation.remaining_bytes(), 0);
    drop(plan);
    drop(seed);
    assert_eq!(budget.used_bytes(), 8576);
    drop(old);
    assert_eq!(budget.used_bytes(), 8576);
    drop(old_reader);
    assert_eq!(budget.used_bytes(), 4288);
    drop((current_table, current_mask, current_params));
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn one_byte_short_refuses_repeatedly_without_charging_future_allocations() {
    let (budget, old) = ResourceBudget::with_initial(8639, 4288);
    for _ in 0..2 {
        assert!(matches!(
            reserve_lighting(&budget, 4352),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 4352,
                reserved_bytes: 4288,
                max_bytes: 8639,
                ..
            })
        ));
        assert_eq!(budget.used_bytes(), 4288);
    }
    drop(old);
    let accepted = reserve_lighting(&budget, 4352).unwrap();
    assert_eq!(budget.used_bytes(), 4352);
    drop(accepted);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn seed_is_the_final_64_byte_table_without_double_charge() {
    let base = LightPlanningBase::AuthoritativeRebuild;
    for count in [0, 1] {
        let table = table(count);
        let bytes = base.allocation_bytes(4096, Some(&table)).unwrap();
        assert_eq!(bytes, 64);
        let (budget, old) = ResourceBudget::with_initial(128, 64);
        let mut plan = pending_plan(&budget, table, bytes);
        let seed = plan.take_recovery_seed();
        assert_eq!(plan.reservation.remaining_bytes(), 0);
        drop(plan);
        assert_eq!(budget.used_bytes(), 128);
        drop(seed);
        assert_eq!(budget.used_bytes(), 64);
        drop(old);
        assert_eq!(budget.used_bytes(), 0);
    }
}

#[test]
fn future_plan_drop_refunds_all_before_any_seed_consumption() {
    let (budget, old) = ResourceBudget::with_initial(8640, 4288);
    let plan = pending_plan(&budget, table(33), 4352);
    assert_eq!(budget.used_bytes(), 8640);
    drop(plan);
    assert_eq!(budget.used_bytes(), 4288);
    drop(old);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn normal_steady_table_is_free_and_recovery_addition_is_checked() {
    let current = LightPlanningBase::Current { refresh: false };
    assert_eq!(current.allocation_bytes(4096, None).unwrap(), 0);
    assert_eq!(current.allocation_bytes(4096, Some(&table(33))).unwrap(), 0);
    let oversized = LightTablePlan {
        rows: Vec::new(),
        ranges: Vec::new(),
        capacity: u64::MAX,
        staging_bytes: 0,
    };
    assert!(
        LightPlanningBase::AuthoritativeRebuild
            .allocation_bytes(64, Some(&oversized))
            .is_err()
    );
}

#[test]
#[should_panic(expected = "恢复种子只能消费一次")]
fn recovery_seed_cannot_be_taken_twice() {
    let (budget, _old) = ResourceBudget::with_initial(128, 64);
    let mut plan = pending_plan(&budget, table(0), 64);
    let _seed = plan.take_recovery_seed();
    let _again = plan.take_recovery_seed();
}
