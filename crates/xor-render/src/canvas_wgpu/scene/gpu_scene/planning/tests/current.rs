//! 空基线恢复与身份/材质正确性回归。
use super::*;

#[test]
fn identical_current_rows_are_zero_but_authoritative_rebuild_writes_every_new_row() {
    let (scene, mesh, bounds) = inputs();
    let limits = wgpu::Limits::default();
    let mut old = GpuScenePlan::plan_initial(&limits, false, &scene, &mesh, &bounds).unwrap();
    old.admit_recovery_scope().unwrap();
    let current = from_rows(&old)
        .plan(&limits, &scene, &mesh, &bounds)
        .unwrap();
    assert_eq!(current.staging_bytes().unwrap(), 0);
    let fresh = GpuScenePlan::plan_initial(&limits, false, &scene, &mesh, &bounds).unwrap();
    assert_eq!(fresh.transforms.values, old.transforms.values);
    assert_eq!(fresh.appearances.values, old.appearances.values);
    assert_eq!(fresh.materials.values, old.materials.values);
    let n = fresh.metadata.values.len();
    let d = fresh.references.values.len();
    let m = fresh.materials.values.len();
    assert_eq!(fresh.transforms.ranges, vec![0..n]);
    assert_eq!(fresh.appearances.ranges, vec![0..n]);
    assert_eq!(fresh.metadata.ranges, vec![0..n]);
    assert_eq!(fresh.references.ranges, vec![0..d]);
    assert_eq!(fresh.materials.ranges, vec![0..m]);
    // 独立按 ABI 字节数与五次实际写入的对齐余量核算。
    assert_eq!(
        fresh.staging_bytes().unwrap(),
        (n * 176 + d * 16 + m * 224 + 5 * 8) as u64
    );
    assert_eq!(fresh.identities.scope(), 0, "纯计划尚未消耗身份域");
}
