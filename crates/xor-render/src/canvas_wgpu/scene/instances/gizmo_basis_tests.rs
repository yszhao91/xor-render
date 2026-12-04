//! 实际冷装配及增量槽写入均保持同一个作者工具基底。
use super::super::mesh::{build_scene, PrimitiveMeshes};
use super::*;
use crate::canvas_scene::CanvasGizmoBasis;
use crate::production::CompiledMaterialLibrary;

#[test]
fn gizmo_basis_is_applied_by_cold_and_incremental_instance_uploads() {
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let mut object = CanvasSceneObject::new("author", CanvasSceneShape::Cube);
    object.selected = true;
    object.position = [3., 4., 5.];
    object.gizmo_basis = CanvasGizmoBasis {
        rotation_xyzw: [0., 0., h, h],
        units_per_author_unit: 0.01,
    };
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Move,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        false,
    );
    let gizmo_slot = mesh.gizmo_instances[0].0;
    let initial = mesh.instances[gizmo_slot as usize].model;
    assert!(initial[0][0].abs() < 1e-6 && (initial[0][1] - 1.).abs() < 1e-6);
    assert_eq!(&initial[3][..3], &[3., 4., 5.]);
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Move);
    scene.objects[0].gizmo_basis.rotation_xyzw = [0., 0., 1., 0.];
    let plan = cache.plan(&scene, CanvasGizmoMode::Move).unwrap();
    let updated = plan
        .writes
        .iter()
        .find(|(slot, _)| *slot == gizmo_slot)
        .unwrap()
        .1
        .model;
    assert_eq!(&updated[0][..3], &[-1., 0., 0.]);
    assert_eq!(&updated[3][..3], &[3., 4., 5.]);
    assert_ne!(
        cache.records[0].state.gizmo_basis,
        scene.objects[0].gizmo_basis
    );
    cache.commit(plan);
    assert_eq!(
        cache.records[0].state.gizmo_basis,
        scene.objects[0].gizmo_basis
    );
    assert!(cache
        .plan(&scene, CanvasGizmoMode::Move)
        .unwrap()
        .writes
        .is_empty());
}
