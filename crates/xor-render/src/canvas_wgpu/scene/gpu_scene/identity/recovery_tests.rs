//! 恢复取号的局部 Atomic 合同；测试不得重置共享生产静态计数器。
use super::*;

#[test]
fn rejected_last_scope_keeps_unbound_keys_and_metadata_intact() {
    let counter = AtomicU32::new(u32::MAX);
    let mut slots = ObjectSlots::empty_unbound();
    slots
        .synchronize(vec![
            ObjectKey::Object("a".into()),
            ObjectKey::Gizmo("a".into()),
        ])
        .unwrap();
    let keys = slots.keys.clone();
    let metadata = slots.metadata.clone();
    assert!(matches!(
        slots.admit_scope_from(&counter),
        Err(CanvasRenderError::SceneIdentityScopeExhausted)
    ));
    assert_eq!(counter.load(Ordering::Relaxed), u32::MAX);
    assert_eq!(slots.scope(), 0);
    assert_eq!(slots.keys, keys);
    assert_eq!(slots.metadata, metadata);
}

#[test]
fn admitted_scope_stamps_once_and_exhausted_counter_never_wraps() {
    let counter = AtomicU32::new(u32::MAX - 1);
    let mut slots = ObjectSlots::empty_unbound();
    slots
        .synchronize(vec![ObjectKey::Object("a".into())])
        .unwrap();
    assert_eq!(slots.admit_scope_from(&counter).unwrap(), u32::MAX - 1);
    assert!(
        slots
            .keys
            .values()
            .all(|id| id.scope == u32::MAX - 1 && id.generation == 1)
    );
    assert!(
        slots
            .metadata
            .iter()
            .all(|meta| meta.scope == u32::MAX - 1 && meta.alive == 1)
    );
    assert_eq!(
        slots.admit_scope_from(&counter).unwrap(),
        u32::MAX - 1,
        "重复准入不另取号"
    );
    let mut next = ObjectSlots::empty_unbound();
    assert!(matches!(
        next.admit_scope_from(&counter),
        Err(CanvasRenderError::SceneIdentityScopeExhausted)
    ));
    assert_eq!(next.scope(), 0);
    assert_eq!(counter.load(Ordering::Relaxed), u32::MAX);
    assert!(matches!(
        allocate_scope(&AtomicU32::new(0)),
        Err(CanvasRenderError::SceneIdentityScopeExhausted)
    ));
}
