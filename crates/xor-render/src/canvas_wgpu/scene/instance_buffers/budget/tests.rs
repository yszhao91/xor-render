//! 场景表联合准入、取消恢复和跨owner退款合同；不创建GPU或提前取得业务scope。
use super::*;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::scene::{bounds::SceneBounds, mesh::SceneMesh},
};

#[test]
fn all_six_replacements_are_rejected_together_without_partial_charge() {
    let (budget, seed) = ResourceBudget::with_initial(2559, 256);
    let caps = [
        Some(1024),
        Some(256),
        Some(256),
        Some(256),
        Some(256),
        Some(256),
    ];
    assert!(matches!(
        reserve_parts(&budget, caps, None),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU场景表缓冲",
            requested_bytes: 2304,
            reserved_bytes: 256,
            max_bytes: 2559,
        })
    ));
    assert_eq!(budget.used_bytes(), 256);
    assert_eq!(seed.bytes(), 256);
}

#[test]
fn recovery_and_cancelled_retry_preserve_old_account_and_cache_owners() {
    let (budget, seeds) = ResourceBudget::with_initial_parts(1024, [112, 16, 16, 48, 224, 32]);
    let cache = seeds.each_ref().map(Clone::clone);
    let (_, admitted) = reserve_parts(&budget, [None; 6], Some(seed_parts(true, true))).unwrap();
    assert_eq!(budget.used_bytes(), 896);
    drop(admitted);
    assert_eq!(budget.used_bytes(), 448, "取消恢复不能遗留plan费用");
    let (_, admitted) = reserve_parts(&budget, [None; 6], Some(seed_parts(true, true))).unwrap();
    drop(seeds);
    assert_eq!(budget.used_bytes(), 896, "旧缓存仍强持有旧GPU表");
    drop(cache);
    assert_eq!(budget.used_bytes(), 448);
    drop(admitted);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn only_replaced_allocations_charge_and_alias_last_owner_refunds() {
    let (budget, seeds) = ResourceBudget::with_initial_parts(1024, [112, 16, 16, 48, 224, 32]);
    let (mut replacements, _) =
        reserve_parts(&budget, [None, None, None, None, Some(256), None], None).unwrap();
    let lease = replacements[4].take().unwrap();
    let copy = lease.clone();
    let material_bind_group = lease.clone();
    assert_eq!(budget.used_bytes(), 704);
    drop(lease);
    drop(copy);
    assert_eq!(budget.used_bytes(), 704);
    drop(material_bind_group);
    assert_eq!(budget.used_bytes(), 448);
    drop(seeds);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn raw_seed_deficit_rejects_empty_plan_and_preserves_user_limit() {
    let (budget, seed) = ResourceBudget::with_initial(127, INSTANCE_STRIDE);
    assert!(matches!(
        AttributeBufferPlan::admit(None, &budget, false),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU场景表缓冲",
            requested_bytes: 0,
            reserved_bytes: 144,
            max_bytes: 127,
        })
    ));
    assert_eq!(budget.limit_bytes(), 127);
    assert_eq!(budget.used_bytes(), seed.bytes());
}

#[test]
fn empty_authoritative_recovery_charges_real_storage_seeds_before_scope() {
    let (budget, old) = ResourceBudget::with_initial(543, 256);
    let result = super::super::InstanceBuffers::plan_initial(
        &wgpu::Limits::default(),
        true,
        true,
        &CanvasSceneSnapshot::default(),
        &SceneMesh::default(),
        &SceneBounds::default(),
        &budget,
    );
    assert!(matches!(
        result,
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU场景表缓冲",
            requested_bytes: 448,
            reserved_bytes: 256,
            max_bytes: 543,
        })
    ));
    assert_eq!(budget.used_bytes(), old.bytes());
}

#[test]
fn aggregate_capacity_overflow_is_structured_without_changing_account() {
    let (budget, old) = ResourceBudget::with_initial(u64::MAX, 256);
    assert!(matches!(
        reserve_parts(
            &budget,
            [Some(u64::MAX), Some(1), None, None, None, None],
            None
        ),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "GPU场景表预算算术",
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), old.bytes());
}
