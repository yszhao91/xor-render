use super::plan::upload_cost;
use crate::canvas_wgpu::scene::gpu_scene::{
    buffers::TablePatch, ObjectKey, ObjectMeta, ObjectSlots,
};

#[test]
fn metadata_sparse_packet_accounts_for_addresses_header_and_alignment() {
    let sparse = (0..2048)
        .map(|i| (i * 2, ObjectMeta::default()))
        .collect::<Vec<_>>();
    let sparse = TablePatch::new(sparse);
    let (staging, patch) = upload_cost(&sparse, 256).unwrap();
    assert!(staging >= 2048 * 52 + 16 + 8);
    assert!(patch >= 2048 * 52 + 16 + 256);
    let dense = (0..2048)
        .map(|i| (i, ObjectMeta::default()))
        .collect::<Vec<_>>();
    assert_eq!(
        upload_cost(&TablePatch::new(dense), 256).unwrap(),
        (2048 * 48 + 8, 0)
    );
    // 长连续区也能启用Scatter；单行稀疏区的Copy余量可能掩盖包地址费用。
    let clusters = (0..256)
        .flat_map(|group| (0..128).map(move |row| (group * 129 + row, ObjectMeta::default())))
        .collect::<Vec<_>>();
    assert_eq!(
        upload_cost(&TablePatch::new(clusters), 256).unwrap().0,
        32768 * 52 + 16 + 8
    );
    assert!(upload_cost(&sparse, u64::MAX).is_err());
}

#[test]
fn recycled_slot_never_inherits_layers_and_arc_keys_keep_domains() {
    let owner: std::sync::Arc<str> = "part".into();
    let object = ObjectKey::Object(owner.clone());
    let gizmo = ObjectKey::Gizmo(owner);
    let mut slots = ObjectSlots::empty_with_scope(9);
    slots
        .synchronize(vec![object.clone(), gizmo.clone()])
        .unwrap();
    let old = slots.keys[&object];
    assert_ne!(old.slot, slots.keys[&gizmo].slot);
    slots.metadata[old.slot as usize].layer_data = [u32::MAX, 1 << 31, 7, 0];
    slots.synchronize(vec![gizmo.clone()]).unwrap();
    assert_eq!(slots.metadata[old.slot as usize].layer_data, [0; 4]);
    let next = ObjectKey::Object("new".into());
    slots.synchronize(vec![gizmo, next.clone()]).unwrap();
    assert_eq!(slots.keys[&next].slot, old.slot);
    assert_eq!(slots.keys[&next].generation, old.generation + 1);
    assert_eq!(slots.metadata[old.slot as usize].layer_data, [0; 4]);
}

#[test]
fn policy_metadata_plan_preserves_coverage_seed_and_rejects_conflicts_without_mutation() {
    use super::{metadata::plan_metadata, ObjectMetaWrite};
    let object = ObjectKey::Object("part".into());
    let gizmo = ObjectKey::Gizmo("part".into());
    let mut slots = ObjectSlots::empty_with_scope(9);
    slots
        .synchronize(vec![object.clone(), gizmo.clone()])
        .unwrap();
    for row in &mut slots.metadata {
        row.layer_data = [1, 1, 0, 0];
    }
    let original = slots.metadata.clone();
    let write = |owner: ObjectKey, shadow_flags| ObjectMetaWrite {
        owner,
        interaction_flags: 0,
        layers: 1,
        lighting_layers: 1,
        shadow_flags,
    };
    let plan = plan_metadata(&slots, &slots.metadata, &[write(object.clone(), 6)]).unwrap();
    assert_eq!(plan.len(), 1);
    let (slot, updated) = plan[0];
    assert_ne!(original[slot].coverage_seed, [0; 4]);
    assert_eq!(updated.coverage_seed, original[slot].coverage_seed);
    assert_eq!(plan[0].1.layer_data, [1, 1, 6, 0]);
    assert_eq!(
        upload_cost(&TablePatch::new(plan), 256).unwrap(),
        (48 + 8, 0),
        "政策/seed行48B及原Copy头，没有112B变换费用"
    );
    assert_eq!(slots.metadata, original, "只读计划不提前改变当前owner状态");
    assert!(plan_metadata(
        &slots,
        &slots.metadata,
        &[write(object.clone(), 6), write(object.clone(), 2)]
    )
    .is_err());
    for invalid_flags in [4, 5, 8] {
        assert!(plan_metadata(
            &slots,
            &slots.metadata,
            &[write(object.clone(), invalid_flags)]
        )
        .is_err());
    }
    let retry = plan_metadata(
        &slots,
        &slots.metadata,
        &[write(object, 7), write(gizmo, 0)],
    )
    .unwrap();
    assert_eq!(retry.len(), 1, "不变工具行保留0且不重复上传");
    assert_eq!(retry[0].1.layer_data[2], 7);
    assert_eq!(slots.metadata, original);
}

#[test]
fn scatter_threshold_counts_runs_not_rows() {
    for groups in [0, 1, 255, 256, 257] {
        let writes = (0..groups)
            .flat_map(|i| [3 * i, 3 * i + 1])
            .map(|slot| (slot, ObjectMeta::default()))
            .collect();
        let patch = TablePatch::new(writes);
        assert_eq!(patch.ranges.len(), groups);
        assert_eq!(patch.scatter_candidate(), groups >= 256);
        let (staging, scatter) = upload_cost(&patch, 256).unwrap();
        let copy = groups as u64 * (2 * 48 + 8);
        if groups < 256 {
            assert_eq!((staging, scatter), (copy, 0));
        } else {
            let packet = 16 + groups as u64 * 2 * 52;
            assert_eq!((staging, scatter), (packet + 8, packet + 256));
        }
    }
}
