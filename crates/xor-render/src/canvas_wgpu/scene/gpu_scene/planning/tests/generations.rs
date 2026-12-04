//! 空基线恢复与身份/材质正确性回归。
use super::*;

#[test]
fn recovery_never_inherits_old_generations_tombstones_or_material_free_slots() {
    let (scene, mesh, bounds) = inputs();
    let limits = wgpu::Limits::default();
    let fresh = GpuScenePlan::plan_initial(&limits, false, &scene, &mesh, &bounds).unwrap();
    let mut stale = from_rows(&fresh);
    stale.identities = ObjectSlots::empty_with_scope(99);
    let old = ObjectKey::Object("retired".into());
    let kept = ObjectKey::Object("stale-kept".into());
    stale
        .identities
        .synchronize(vec![old.clone(), kept.clone()])
        .unwrap();
    stale.identities.synchronize(vec![kept]).unwrap();
    let previous = MaterialParameters {
        base_color: [9.0; 4],
        ..Default::default()
    };
    stale.material_slots = MaterialSlots::default();
    let (_, old_rows) = stale
        .material_slots
        .synchronize(&[previous, previous], Vec::new())
        .unwrap();
    stale.materials = retained(&old_rows);
    let current = stale.plan(&limits, &scene, &mesh, &bounds).unwrap();
    assert!(
        current
            .metadata
            .values
            .iter()
            .any(|meta| meta.alive == 0 || meta.generation > 1)
    );
    assert!(current.references.values.iter().all(|id| id.scope == 99));
    assert!(
        fresh
            .metadata
            .values
            .iter()
            .all(|meta| meta.generation == 1 && meta.alive == 1 && meta.scope == 0)
    );
    assert!(fresh.identities.keys.keys().all(|key| key != &old));
    assert!(fresh.material_slots.free.is_empty());
    assert_eq!(
        fresh.material_slots.keys.len(),
        fresh.materials.values.len()
    );
    assert!(!fresh.materials.values.contains(&previous));
}
