use super::*;
use identity::ObjectKey;

#[test]
fn abi_v8_matches_wgsl_stride_and_offsets() {
    assert_eq!(std::mem::size_of::<ObjectTransform>(), 112);
    assert_eq!(std::mem::offset_of!(ObjectTransform, model), 0);
    assert_eq!(std::mem::offset_of!(ObjectTransform, normal), 64);
    assert_eq!(std::mem::size_of::<ObjectAppearance>(), 16);
    assert_eq!(std::mem::size_of::<ObjectRef>(), 16);
    assert_eq!(std::mem::size_of::<ObjectMeta>(), 48);
    assert_eq!(std::mem::offset_of!(ObjectMeta, layer_data), 16);
    assert_eq!(std::mem::offset_of!(ObjectMeta, coverage_seed), 32);
    assert_eq!(std::mem::offset_of!(ObjectRef, generation), 4);
    assert_eq!(std::mem::offset_of!(ObjectRef, scope), 8);
    assert_eq!(std::mem::offset_of!(ObjectRef, material_slot), 12);
}

#[test]
fn interaction_flags_are_separate_from_transform_and_preserve_normal_xyz() {
    let base = super::super::mesh::SceneInstance::new(
        xor_math::Mat4::from_translation(xor_math::Vec3::new(2.0, 3.0, 4.0)),
        [0.35, 1.25, 2.0, 1.0],
    );
    assert_eq!(
        base.interaction_flags(),
        0,
        "HDR tint和平移不能变成选择/悬停"
    );
    let transform = ObjectTransform::from(base);
    for (selected, hovered, flags) in [
        (false, false, 0),
        (false, true, 1),
        (true, false, 2),
        (true, true, 3),
    ] {
        let instance = base.with_interaction(selected, hovered);
        assert_eq!(instance.interaction_flags(), flags);
        assert_eq!(ObjectTransform::from(instance), transform);
        assert_eq!(
            ObjectAppearance::from(instance),
            ObjectAppearance::from(base)
        );
        super::super::instances::validate_instance(&instance, "part").unwrap();
    }
    // E88已定义bit2工具直通，非法边界从bit3起；原选择/悬停两位语义保持。
    for invalid in [-1.0, 0.5, 8.0, 255.0] {
        let mut instance = base;
        instance.normal[1][3] = invalid;
        assert!(super::super::instances::validate_instance(&instance, "part").is_err());
    }
}

#[test]
fn reorder_hide_and_submesh_keys_preserve_identity_but_delete_reuse_changes_generation() {
    let mut slots = ObjectSlots::default();
    let a = ObjectKey::Object("a".into());
    let b = ObjectKey::Object("b".into());
    let gizmo = ObjectKey::Gizmo("a".into());
    slots
        .synchronize(vec![a.clone(), b.clone(), gizmo.clone()])
        .unwrap();
    let first = slots.keys[&a];
    assert_ne!(first.slot, slots.keys[&gizmo].slot);
    slots
        .synchronize(vec![b.clone(), a.clone(), a.clone(), gizmo])
        .unwrap();
    assert_eq!(slots.keys[&a], first);
    // 隐藏对象仍在完整源对象列表中；是否存在绘制引用不改变其身份。
    slots.synchronize(vec![a.clone(), b.clone()]).unwrap();
    assert_eq!(slots.keys[&a], first);
    slots.synchronize(vec![b.clone()]).unwrap();
    let c = ObjectKey::Object("c".into());
    slots.synchronize(vec![b, c.clone()]).unwrap();
    let reused = slots.keys[&c];
    assert_eq!(reused.slot, first.slot);
    assert_eq!(reused.generation, first.generation + 1);
    assert_eq!(reused.scope, first.scope);
    let mut another = ObjectSlots::default();
    another.synchronize(vec![a.clone()]).unwrap();
    assert_ne!(another.keys[&a].scope, first.scope);
}

#[test]
fn exhausted_generation_retires_instead_of_wrapping_into_stale_reference() {
    let mut slots = ObjectSlots::default();
    let old = ObjectKey::Object("old".into());
    slots.synchronize(vec![old.clone()]).unwrap();
    let id = slots.keys[&old];
    slots.metadata[id.slot as usize].generation = u32::MAX;
    slots.keys.get_mut(&old).unwrap().generation = u32::MAX;
    slots.synchronize(Vec::new()).unwrap();
    assert_eq!(slots.metadata[0].generation, u32::MAX);
    assert_eq!(slots.metadata[0].alive, 0);
    let next = ObjectKey::Object("new".into());
    slots.synchronize(vec![next.clone()]).unwrap();
    assert_ne!(slots.keys[&next].slot, id.slot);
}
