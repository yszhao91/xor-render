//! 复用绘制矩阵时仍保留身份、只读计划和仿射法线合同。
use super::super::{
    bounds::SceneBounds,
    mesh::{PrimitiveMeshes, SceneMesh, build_scene},
};
use super::*;
use crate::canvas_wgpu::object_transform;
use crate::production::CompiledMaterialLibrary;

fn capture(scene: &CanvasSceneSnapshot) -> (PersistentInstances, SceneMesh) {
    let mesh = build_scene(
        scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(scene, &mesh, CanvasGizmoMode::Hidden);
    (cache, mesh)
}

fn plan(
    cache: &PersistentInstances,
    scene: &CanvasSceneSnapshot,
    mesh: &SceneMesh,
) -> InstanceChanges {
    cache
        .plan_delta_with_mesh(scene, &[0], CanvasGizmoMode::Hidden, true, mesh)
        .unwrap()
}

#[test]
fn translation_and_interaction_reuse_basis_without_persistent_matrix_cache() {
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.position = [400.0, -100.0, 25.0];
    object.rotation_degrees = [23.0, -47.0, 91.0];
    object.scale = [-2.0, 0.125, 3.0];
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let (mut cache, mut mesh) = capture(&scene);
    let old = mesh.instances[0];
    let record_pointer = cache.records.as_ptr();
    let capacity = cache.capacity_bytes();
    // 使用绝对平移往返，不用连续 delta 累加制造漂移；每次提交同一生产实例镜像。
    for position in [
        [10_000_000.0, -20.0, 90.0],
        [0.125, 2.0, -3.0],
        [400.0, -100.0, 25.0],
    ] {
        scene.objects[0].position = position;
        scene.objects[0].selected = true;
        scene.objects[0].hovered = true;
        let changes = plan(&cache, &scene, &mesh);
        assert_eq!(changes.transforms.len(), 1);
        let instance = changes.writes[0].1;
        assert_eq!(&instance.model[..3], &old.model[..3]);
        assert_eq!(
            instance.model[3],
            [position[0], position[1], position[2], 1.0]
        );
        for column in 0..3 {
            assert_eq!(&instance.normal[column][..3], &old.normal[column][..3]);
        }
        assert!(instance.mirrored());
        assert_eq!(instance.interaction_flags(), 3);
        validate_instance(&instance, "part").unwrap();
        mesh.replace_instance(0, instance);
        cache.commit(changes);
    }
    scene.objects[0].hovered = false;
    let interaction = plan(&cache, &scene, &mesh);
    assert!(
        interaction.transforms.is_empty(),
        "交互修改不准备世界边界矩阵"
    );
    assert_eq!(interaction.writes[0].1.model, old.model);
    assert_eq!(cache.records.as_ptr(), record_pointer);
    assert_eq!(cache.capacity_bytes(), capacity);
}

#[test]
fn prepared_transform_and_bounds_match_rebuild_for_rotation_and_cancelled_plans() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let (mut cache, mut mesh) = capture(&scene);
    let mut bounds = SceneBounds::build(&scene, &PrimitiveMeshes::new(), &HashMap::new()).unwrap();
    let old_root = bounds.root();
    scene.objects[0].rotation_degrees = [37.0, 15.0, -72.0];
    scene.objects[0].scale = [0.3, 2.5, 10.0];
    let abandoned = plan(&cache, &scene, &mesh);
    let abandoned_bounds = bounds
        .plan_delta_prepared(&scene, &[0], abandoned.prepared_transforms())
        .unwrap()
        .unwrap();
    assert_eq!(abandoned_bounds.len(), 1);
    drop(abandoned_bounds);
    drop(abandoned);
    assert_eq!(bounds.root(), old_root);
    assert_eq!(cache.records[0].state.rotation, [0.0; 3]);
    // 未提交的中间版本不得泄漏；下一包从仍有效的旧镜像准备新的绝对位姿。
    scene.objects[0].position = [35.0, -70.0, 9.0];
    let changes = plan(&cache, &scene, &mesh);
    let expected = SceneInstance::new(
        object_transform(&scene.objects[0]),
        super::super::mesh::geometry::business_tint(),
    );
    assert_eq!(changes.writes[0].1, expected);
    let changes_bounds = bounds
        .plan_delta_prepared(&scene, &[0], changes.prepared_transforms())
        .unwrap()
        .unwrap();
    mesh.replace_instance(0, changes.writes[0].1);
    cache.commit(changes);
    bounds.commit(changes_bounds);
    assert_eq!(
        bounds.root(),
        SceneBounds::build(&scene, &PrimitiveMeshes::new(), &HashMap::new())
            .unwrap()
            .root()
    );
    assert!(plan(&cache, &scene, &mesh).writes.is_empty());
}

#[test]
fn remapped_sources_and_invalid_bounds_never_borrow_stale_instance_slots() {
    let mut scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|index| CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    };
    let (mut cache, mut mesh) = capture(&scene);
    scene.objects.reverse();
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
    cache.commit(cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap());
    let bounds = SceneBounds::build(&scene, &PrimitiveMeshes::new(), &HashMap::new()).unwrap();
    scene.objects[0].position = [f32::MAX / 8.0, 0.0, 0.0];
    let changes = plan(&cache, &scene, &mesh);
    assert_eq!(changes.writes[0].0, 2);
    assert_eq!(changes.transforms[0].0, 0);
    assert!(
        bounds
            .plan_delta_prepared(&scene, &[0], changes.prepared_transforms())
            .is_err()
    );
    assert_eq!(cache.records[2].state.position, [0.0; 3]);
    assert_eq!(mesh.instances[2].model[3], [0.0, 0.0, 0.0, 1.0]);
    scene.objects[0].position = [30.0, 20.0, -10.0];
    let valid = plan(&cache, &scene, &mesh);
    assert!(
        bounds
            .plan_delta_prepared(&scene, &[0], valid.prepared_transforms())
            .unwrap()
            .is_some()
    );
    mesh.instance_objects[2] = Some("wrong-owner".into());
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
}

#[test]
fn compact_matrix_indices_follow_multi_submesh_permutation_and_cancelled_plans() {
    use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
    let mut scene = CanvasSceneSnapshot {
        objects: (0..73)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube);
                object.mesh_asset = Some("two-slots".into());
                object.position = [index as f32 * 3.0, 0.0, 0.0];
                object
            })
            .collect(),
        ..Default::default()
    };
    let vertex = RenderMeshVertex {
        position: [0.0; 3],
        normal: [0.0, 1.0, 0.0],
        uv: [0.0; 2],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let asset = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "two-slots".into(),
        revision: 1,
        vertices: vec![vertex; 3].into(),
        indices: vec![0, 1, 2, 0, 2, 1].into(),
        submeshes: (0..2)
            .map(|slot| RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: slot * 3,
                index_count: 3,
                material_slot: slot,
                default_material: None,
            })
            .collect(),
    };
    let assets = HashMap::from([(asset.key.clone(), asset)]);
    let primitives = PrimitiveMeshes::new();
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &primitives,
        &assets,
        &CompiledMaterialLibrary::default(),
        true,
    );
    assert_eq!(mesh.batches.len(), 2);
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    let bounds = SceneBounds::build(&scene, &primitives, &assets).unwrap();
    let indices = [0, 3, 8, 11, 19, 34, 72];
    for &index in &indices {
        scene.objects[index].selected = true;
        if index != 11 {
            scene.objects[index].position[1] = 5.0 + index as f32;
        }
    }
    let changes = cache
        .plan_delta_with_mesh(&scene, &indices, CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert_eq!(changes.writes.len(), indices.len() * 2);
    assert!(changes.writes.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(changes.transforms.len(), indices.len() - 1);
    let frozen = phase_reference::plan::<false>(&cache, &scene, &indices, &mesh).unwrap();
    frozen.assert_current(&changes);
    let changed_bounds = bounds
        .plan_delta_prepared(&scene, &indices, changes.prepared_transforms())
        .unwrap()
        .unwrap();
    let rebuilt = SceneBounds::build(&scene, &primitives, &assets).unwrap();
    for (source, bound) in bounds.changed_world_records(&changed_bounds) {
        assert_eq!(bound, rebuilt.world_at(source));
    }
    drop(changed_bounds);
    drop(changes);
    for &source in &indices {
        assert!(!cache.records[source].state.selected);
        for &slot in &cache.records[source].slots {
            assert_eq!(mesh.instances[slot as usize].interaction_flags(), 0);
        }
    }
}

#[test]
fn unchanged_and_material_only_plans_do_not_reserve_empty_instance_vectors() {
    let mut scene = CanvasSceneSnapshot {
        objects: (0..257)
            .map(|index| CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    };
    let (cache, mesh) = capture(&scene);
    let indices = (0..scene.objects.len()).collect::<Vec<_>>();
    let assert_empty_capacity = |changes: &InstanceChanges| {
        assert_eq!(changes.states.capacity(), 0);
        assert_eq!(changes.writes.capacity(), 0);
        assert_eq!(changes.transforms.capacity(), 0);
    };
    assert_empty_capacity(&cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap());
    assert_empty_capacity(
        &cache
            .plan_delta_with_mesh(&scene, &indices, CanvasGizmoMode::Hidden, true, &mesh)
            .unwrap(),
    );
    scene.objects[17].material.inline_surface.roughness = 0.123;
    let material = cache
        .plan_delta_with_mesh(&scene, &indices, CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert_empty_capacity(&material);
    assert_eq!(material.surfaces.len(), 1);
    assert_eq!(material.materials.len(), 1);
    assert_eq!(
        std::mem::size_of::<(usize, usize)>(),
        2 * std::mem::size_of::<usize>()
    );
}
