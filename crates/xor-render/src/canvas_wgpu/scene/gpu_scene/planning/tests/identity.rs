//! 空基线恢复与身份/材质正确性回归。
use super::*;

#[test]
fn source_identity_bounds_and_multisubmesh_draws_share_one_admitted_scope() {
    let (mut scene, mut mesh, bounds) = inputs();
    scene.objects[1].layers = crate::canvas_scene::CanvasLayerMask::from_bits(1 << 31);
    scene.objects[1].lighting_layers = crate::canvas_scene::CanvasLayerMask::ALL;
    scene.objects[2].layers = crate::canvas_scene::CanvasLayerMask::NONE;
    scene.objects[2].lighting_layers = crate::canvas_scene::CanvasLayerMask::from_bits(1 << 31);
    // 不同装配参数索引指向相同数值，恢复仍须去重为同一实际材质槽。
    let draw_indices = mesh
        .instance_objects
        .iter()
        .enumerate()
        .filter_map(|(i, id)| (id.as_deref() == Some("draw")).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(draw_indices.len(), 2);
    let alias = mesh.material_parameters[mesh.instance_materials[draw_indices[0]] as usize];
    let alias_index = mesh.material_parameters.len() as u32;
    mesh.material_parameters.push(alias);
    mesh.instance_materials[draw_indices[1]] = alias_index;
    let mut plan =
        GpuScenePlan::plan_initial(&wgpu::Limits::default(), true, &scene, &mesh, &bounds).unwrap();
    assert_eq!(plan.identities.keys.len(), 4, "三来源身份与独立Gizmo身份");
    assert_eq!(plan.metadata.values.len(), 4);
    assert_eq!(
        plan.references.values.len(),
        3,
        "双子网格两引用与一个工具引用，不等同四来源身份行"
    );
    let draw = plan.identities.keys[&ObjectKey::Object("draw".into())];
    let hidden = plan.identities.keys[&ObjectKey::Object("hidden".into())];
    let proxy = plan.identities.keys[&ObjectKey::Object("pick-only".into())];
    let gizmo = plan.identities.keys[&ObjectKey::Gizmo("draw".into())];
    assert_ne!(draw.slot, gizmo.slot);
    assert_eq!(plan.metadata.values[draw.slot as usize].reserved, 2);
    assert_eq!(plan.metadata.values[hidden.slot as usize].reserved, 1);
    assert_eq!(plan.metadata.values[proxy.slot as usize].reserved, 0);
    assert_eq!(
        plan.metadata.values[hidden.slot as usize].layer_data,
        [1 << 31, u32::MAX, 1, 0]
    );
    assert_eq!(
        plan.metadata.values[proxy.slot as usize].layer_data,
        [0, 1 << 31, 0, 0],
        "不可见且无draw的来源仍保存独立光照membership"
    );
    let bounds_plan = plan.bounds.as_ref().unwrap();
    assert_eq!(
        bounds_plan.source_slots,
        [draw.slot, hidden.slot, proxy.slot]
    );
    assert_eq!(bounds_plan.table.ranges, vec![0..4]);
    for slot in [hidden.slot, proxy.slot, gizmo.slot] {
        assert_eq!(
            bounds_plan.table.values[slot as usize],
            ObjectBounds::default()
        );
    }
    let refs_before = plan
        .references
        .values
        .iter()
        .map(|id| (id.slot, id.generation, id.material_slot))
        .collect::<Vec<_>>();
    let ranges_before = plan.metadata.ranges.clone();
    plan.admit_recovery_scope().unwrap();
    let scope = plan.identities.scope();
    assert_ne!(scope, 0);
    assert!(
        plan.identities
            .keys
            .values()
            .all(|id| id.scope == scope && id.generation == 1)
    );
    assert!(
        plan.references
            .values
            .iter()
            .all(|id| id.scope == scope && id.generation == 1)
    );
    assert!(
        plan.metadata
            .values
            .iter()
            .all(|meta| meta.scope == scope && meta.generation == 1 && meta.alive == 1)
    );
    assert_eq!(plan.identities.metadata, plan.metadata.values);
    assert_eq!(plan.metadata.ranges, ranges_before);
    assert_eq!(
        plan.references
            .values
            .iter()
            .map(|id| (id.slot, id.generation, id.material_slot))
            .collect::<Vec<_>>(),
        refs_before
    );
    let material = plan.references.values[draw_indices[0]].material_slot;
    assert_eq!(
        plan.references.values[draw_indices[1]].material_slot,
        material
    );
    assert_eq!(plan.material_slots.counts[material as usize], 2);
    assert_eq!(
        plan.material_slots.counts.iter().sum::<u32>() as usize,
        mesh.instances.len()
    );
    let again = plan.identities.scope();
    plan.admit_recovery_scope().unwrap();
    assert_eq!(plan.identities.scope(), again);
}
