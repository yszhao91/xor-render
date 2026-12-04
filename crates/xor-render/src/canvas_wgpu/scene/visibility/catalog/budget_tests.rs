//! 实际纯目录计划到收费凭证：固定params与共用scratch只计一次。
use super::plan::VisibilityMeshPlan;
use super::tests::fixture;
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn visibility_cpu_plan_admits_exact_descriptors_including_bind_group_only_bases() {
    for count in [0, 1, 257] {
        for spatial in [false, true] {
            let (bounds, mesh) = fixture(count);
            let pure = VisibilityMeshPlan::new(
                &wgpu::Limits::default(),
                &mesh,
                &bounds,
                256,
                u64::MAX,
                spatial,
            )
            .unwrap();
            let capacity = pure.capacity_bytes;
            let scratch =
                pure.layout.scan.bytes + pure.tree.as_ref().map_or(0, |t| t.stats_bytes());
            let tree = pure.tree.as_ref().map(|t| t.gpu_bytes());
            let (budget, params) = ResourceBudget::with_initial(capacity, 4096);
            let admitted = pure.admit(&budget).unwrap();
            assert_eq!(admitted.capacity_bytes, capacity);
            assert_eq!(admitted.staging_bytes, 0);
            assert_eq!(admitted.leases.directory.scratch.bytes(), scratch);
            assert_eq!(
                admitted.leases.directory.bases.bytes(),
                admitted.plan.bases.len() as u64
            );
            assert_eq!(admitted.leases.hierarchy.as_ref().map(|l| l.bytes()), tree);
            assert_eq!(budget.used_bytes(), capacity);
            drop(admitted);
            assert_eq!(budget.used_bytes(), 4096);
            drop(params);
            assert_eq!(budget.used_bytes(), 0);
        }
    }
}

#[test]
fn visibility_cpu_second_catalog_keeps_old_versions_in_joint_admission_and_can_retry() {
    let (bounds, mesh) = fixture(257);
    let build = || {
        VisibilityMeshPlan::new(
            &wgpu::Limits::default(),
            &mesh,
            &bounds,
            256,
            u64::MAX,
            true,
        )
        .unwrap()
    };
    let capacity = build().capacity_bytes;
    let (budget, _params) = ResourceBudget::with_initial(capacity, 4096);
    let old = build().admit(&budget).unwrap();
    assert!(build().admit(&budget).is_err());
    assert_eq!(budget.used_bytes(), capacity);
    drop(old);
    let next = build().admit(&budget).unwrap();
    assert_eq!(budget.used_bytes(), capacity);
    drop(next);
    assert_eq!(budget.used_bytes(), 4096);
}
