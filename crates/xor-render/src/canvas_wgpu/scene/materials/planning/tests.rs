//! Uniform分配身份、旧owner峰值和纯计划取消合同；不创建GPU或声称设备验收。
use super::*;
use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};

fn key(value: f32) -> MaterialBindingKey {
    let material = ResolvedRenderMaterial::inline(
        "共享材质",
        RenderMaterialSurface {
            roughness: value,
            ..Default::default()
        },
    );
    MaterialBindingKey::new(&material, false)
}

fn budget(limit: u64) -> ResourceBudget {
    let (budget, zero) = ResourceBudget::with_initial(limit, 0);
    drop(zero);
    budget
}

#[test]
fn fallback_distinct_values_share_labels_but_alias_keys_charge_only_once() {
    let budget = budget(448);
    let a = key(0.4);
    let b = key(0.6);
    let mut plan = MaterialBindingPlan::admit(
        HashSet::from([a.clone(), a.clone(), b.clone()]),
        false,
        false,
        &budget,
    )
    .unwrap();
    let first = plan.take_uniform(&a);
    let second = plan.take_uniform(&b);
    plan.assert_consumed();
    assert_eq!(budget.used_bytes(), 448);
    assert_eq!([first.bytes(), second.bytes()], [224, 224]);
    assert!(!first.same_allocation(&second));
    drop((plan, first, second));
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn unconsumed_fallback_plan_refunds_every_admitted_uniform() {
    let budget = budget(448);
    let plan =
        MaterialBindingPlan::admit(HashSet::from([key(0.4), key(0.6)]), false, true, &budget)
            .unwrap();
    assert_eq!(budget.used_bytes(), 448);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn fallback_batch_one_byte_short_rejects_without_partial_charge() {
    let (budget, seed) = ResourceBudget::with_initial(671, 224);
    let denied =
        MaterialBindingPlan::admit(HashSet::from([key(0.4), key(0.6)]), false, true, &budget);
    assert!(matches!(
        denied,
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 448,
            reserved_bytes: 224,
            max_bytes: 671,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 224);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn replaced_fallback_binding_keeps_charge_until_last_reader_releases() {
    let budget = budget(448);
    let old_key = key(0.4);
    let mut old_plan =
        MaterialBindingPlan::admit(HashSet::from([old_key.clone()]), false, false, &budget)
            .unwrap();
    let owner = old_plan.take_uniform(&old_key);
    let reader = owner.clone();
    drop((owner, old_plan));
    let new_plan =
        MaterialBindingPlan::admit(HashSet::from([key(0.6)]), false, true, &budget).unwrap();
    assert_eq!(budget.used_bytes(), 448);
    assert!(MaterialBindingPlan::admit(HashSet::from([key(0.8)]), false, true, &budget).is_err());
    drop(reader);
    assert_eq!(budget.used_bytes(), 224);
    let retry =
        MaterialBindingPlan::admit(HashSet::from([key(0.8)]), false, true, &budget).unwrap();
    drop((new_plan, retry));
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn sampling_is_jointly_admitted_deduplicated_and_cancelled_in_original_ledger() {
    let keys = [key(0.4), key(0.6)];
    let sampling = SamplingKey::from_slots([[1.0; 2]; 5]);
    let slots = keys.iter().cloned().map(|key| (key, sampling)).collect();
    let first_bank = budget(735);
    let denied = MaterialBindingPlan::admit_with_sampling(
        HashSet::from(keys.clone()),
        slots,
        HashMap::new(),
        false,
        true,
        &first_bank,
    );
    assert!(matches!(
        denied,
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 736,
            ..
        })
    ));
    assert_eq!(first_bank.used_bytes(), 0);
    let budget = budget(736);
    let plan = MaterialBindingPlan::admit_with_sampling(
        HashSet::from(keys.clone()),
        keys.into_iter().map(|key| (key, sampling)).collect(),
        HashMap::new(),
        false,
        true,
        &budget,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 736, "两份224B材质加一份共享288B采样");
    drop(plan);
    assert_eq!(budget.used_bytes(), 0, "纯计划取消不能留下参数费用");
}
