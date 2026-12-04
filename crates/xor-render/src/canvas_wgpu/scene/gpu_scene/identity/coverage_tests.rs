//! 真对象槽生命周期证明业务seed稳定；不能仅用hash函数镜像自证。
use super::*;

#[test]
fn mask_area_object_table_seed_survives_reorder_scope_recovery_and_never_inherits_recycled_slot() {
    let a = ObjectKey::Object("business:a".into());
    let b = ObjectKey::Object("business:b".into());
    let c = ObjectKey::Object("business:c".into());
    let gizmo = ObjectKey::Gizmo("business:a".into());
    let mut first = ObjectSlots::empty_with_scope(7);
    first
        .synchronize(vec![a.clone(), b.clone(), gizmo.clone()])
        .unwrap();
    let a_ref = first.keys[&a];
    let b_ref = first.keys[&b];
    let seed = first.metadata[a_ref.slot as usize].coverage_seed;
    assert_ne!(seed, [0; 4]);
    assert_ne!(seed, first.metadata[b_ref.slot as usize].coverage_seed);
    assert_eq!(
        first.metadata[first.keys[&gizmo].slot as usize].coverage_seed,
        [0; 4]
    );
    first
        .synchronize(vec![gizmo.clone(), b.clone(), a.clone()])
        .unwrap();
    assert_eq!(first.keys[&a], a_ref);
    assert_eq!(first.metadata[a_ref.slot as usize].coverage_seed, seed);
    let mut recovered = ObjectSlots::empty_unbound();
    recovered.synchronize(vec![b.clone(), a.clone()]).unwrap();
    recovered.admit_scope_from(&AtomicU32::new(19)).unwrap();
    assert_ne!(recovered.keys[&a].scope, a_ref.scope);
    assert_eq!(
        recovered.metadata[recovered.keys[&a].slot as usize].coverage_seed,
        seed
    );
    first
        .synchronize(vec![b.clone(), gizmo.clone(), c.clone()])
        .unwrap();
    let c_ref = first.keys[&c];
    assert_eq!(c_ref.slot, a_ref.slot, "删除后实际复用原slot");
    assert_ne!(c_ref.generation, a_ref.generation);
    assert_ne!(first.metadata[c_ref.slot as usize].coverage_seed, seed);
    assert_eq!(
        first.metadata[b_ref.slot as usize].coverage_seed,
        recovered.metadata[recovered.keys[&b].slot as usize].coverage_seed
    );
}
