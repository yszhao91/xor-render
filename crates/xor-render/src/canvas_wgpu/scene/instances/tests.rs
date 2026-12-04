use super::super::mesh::SceneMesh;
use super::super::mesh::{PrimitiveMeshes, build_scene};
use super::*;
use crate::canvas_wgpu::object_transform;
use crate::production::{
    CompiledMaterialLibrary, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
};

fn scene(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|index| CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    }
}

fn capture(
    scene: &CanvasSceneSnapshot,
    gizmo: CanvasGizmoMode,
) -> (PersistentInstances, SceneMesh) {
    let mesh = build_scene(
        scene,
        gizmo,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        false,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(scene, &mesh, gizmo);
    (cache, mesh)
}

#[test]
fn hundred_thousand_instances_update_one_slot_and_merge_one_percent_exactly() {
    let mut scene = scene(100_000);
    let (mut cache, mesh) = capture(&scene, CanvasGizmoMode::Hidden);
    assert_eq!(mesh.batches.len(), 1);
    assert_eq!(mesh.instances.len(), 100_000);
    assert_eq!(mesh.vertices.len(), 24);
    assert!(
        cache
            .plan(&scene, CanvasGizmoMode::Hidden)
            .unwrap()
            .writes
            .is_empty()
    );
    scene.objects[50_000].position = [1.0, 2.0, 3.0];
    let one = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert_eq!(one.writes.len(), 1);
    assert_eq!(dirty_ranges(&one.writes), vec![50_000..50_001]);
    assert_eq!(std::mem::size_of::<SceneInstance>(), 144);
    cache.commit(one);
    for object in &mut scene.objects[10_000..11_000] {
        object.selected = true;
    }
    let percent = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert_eq!(percent.writes.len(), 1000);
    assert_eq!(dirty_ranges(&percent.writes), vec![10_000..11_000]);
    assert_eq!(
        percent.writes.len() * std::mem::size_of::<SceneInstance>(),
        144_000
    );
    cache.commit(percent);
    assert!(
        cache
            .plan(&scene, CanvasGizmoMode::Hidden)
            .unwrap()
            .writes
            .is_empty()
    );
}

#[test]
fn reordered_snapshots_keep_id_to_slot_mapping_and_ignore_pick_only_changes() {
    let mut scene = scene(3);
    let (cache, _) = capture(&scene, CanvasGizmoMode::Hidden);
    scene.objects.reverse();
    scene.objects[0].selectable = false;
    scene.objects[0].pick_path.push([4.0, 5.0, 6.0]);
    assert!(
        cache
            .plan(&scene, CanvasGizmoMode::Hidden)
            .unwrap()
            .writes
            .is_empty()
    );
    scene.objects[0].position[0] = 4.0;
    assert_eq!(
        cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap().writes[0].0,
        2
    );
}

#[test]
fn source_remap_commits_atomically_before_numeric_delta_and_keeps_original_draw_slots() {
    let mut scene = scene(8);
    let (mut cache, _) = capture(&scene, CanvasGizmoMode::Hidden);
    let pointer = cache.records.as_ptr();
    let capacity = cache.capacity_bytes();
    scene.objects.reverse();
    // 新来源顺序不能借用尚未提交的旧映射；计划阶段不修改持久缓存。
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
    let remap = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
    cache.commit(remap);
    scene.objects[0].position[0] = 4.0;
    scene.objects[0].material.inline_surface.roughness = 0.23;
    let plan = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert_eq!(plan.writes[0].0, 7, "来源0现在对应原part-7绘制槽位");
    assert_eq!(plan.materials[0].0, 7);
    assert!(plan.source_records.is_none(), "k规模Delta不复制N来源映射");
    cache.commit(plan);
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .unwrap()
            .writes
            .is_empty()
    );
    assert_eq!(cache.records.as_ptr(), pointer);
    assert_eq!(cache.capacity_bytes(), capacity);
    let state = cache.records[7].state;
    assert!(
        cache
            .plan_delta(&scene, &[usize::MAX], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
    assert_eq!(cache.records[7].state.position, state.position);
    // 身份被改但来源索引未变时必须完整装配，不能更新碰巧相同布局的缓存。
    scene.objects[0].id = "different-object".into();
    assert!(
        cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none()
    );
}

#[test]
fn sparse_updates_do_not_upload_unchanged_gaps() {
    let mut scene = scene(8);
    let (cache, _) = capture(&scene, CanvasGizmoMode::Hidden);
    for index in [0, 1, 4, 7] {
        scene.objects[index].selected = true;
    }
    let changes = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert_eq!(dirty_ranges(&changes.writes), vec![0..2, 4..5, 7..8]);
}

#[test]
fn selected_object_motion_updates_world_gizmo_anchor_without_rebuilding_geometry() {
    let mut scene = scene(3);
    scene.objects[0].selected = true;
    let (mut cache, mesh) = capture(&scene, CanvasGizmoMode::Move);
    assert_eq!(mesh.gizmo_instances.len(), 1);
    scene.objects[0].position = [4.0, 5.0, 6.0];
    let changes = cache.plan(&scene, CanvasGizmoMode::Move).unwrap();
    assert_eq!(changes.writes.len(), 2);
    assert_eq!(dirty_ranges(&changes.writes), vec![0..1, 3..4]);
    cache.commit(changes);
    // 世界轴向工具保持尺寸/方向，旋转或非均匀缩放只改变对象记录。
    scene.objects[0].rotation_degrees = [10.0, 20.0, 30.0];
    scene.objects[0].scale = [1.0, 2.0, 0.5];
    let changes = cache.plan(&scene, CanvasGizmoMode::Move).unwrap();
    assert_eq!(changes.writes.len(), 1);
    assert_eq!(changes.writes[0].0, 0);
}

#[test]
fn structure_assets_and_selected_gizmo_changes_invalidate_the_fast_path() {
    let base = scene(2);
    let (mut cache, _) = capture(&base, CanvasGizmoMode::Hidden);
    let mut changed = base.clone();
    changed.objects[0].material.inline_surface.roughness = 0.2;
    assert!(cache.plan(&changed, CanvasGizmoMode::Hidden).is_none());
    changed = base.clone();
    changed.objects[0].visible = false;
    assert!(cache.plan(&changed, CanvasGizmoMode::Hidden).is_none());
    changed = base.clone();
    changed.objects[0].mesh_asset = Some("new-mesh".into());
    assert!(cache.plan(&changed, CanvasGizmoMode::Hidden).is_none());
    cache.invalidate();
    assert!(cache.plan(&base, CanvasGizmoMode::Hidden).is_none());
    let (gizmo_cache, _) = capture(&base, CanvasGizmoMode::Move);
    changed = base.clone();
    changed.objects[0].selected = true;
    assert!(gizmo_cache.plan(&changed, CanvasGizmoMode::Move).is_none());
}

#[test]
fn multi_material_object_updates_all_submesh_slots() {
    let mut scene = scene(1);
    scene.objects[0].mesh_asset = Some("two-slots".into());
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
        submeshes: vec![
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                default_material: None,
            },
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,
                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 3,
                index_count: 3,
                material_slot: 1,
                default_material: None,
            },
        ],
    };
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::from([(asset.key.clone(), asset)]),
        &CompiledMaterialLibrary::default(),
        false,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    scene.objects[0].scale = [-1.0, -2.0, 0.5];
    let changes = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert_eq!(changes.writes.len(), 2);
    assert_eq!(changes.writes[0].1, changes.writes[1].1);
    assert_eq!(dirty_ranges(&changes.writes), vec![0..2]);
    validate_instance(&changes.writes[0].1, "part-0").unwrap();
}

#[test]
fn invalid_identity_and_singular_transforms_are_rejected_before_upload() {
    let mut scene = scene(2);
    scene.objects[1].id = scene.objects[0].id.clone();
    assert!(validate_scene(&scene).is_err());
    scene.objects[1].id = "second".into();
    scene.objects[0].position[0] = f32::NAN;
    assert!(validate_scene(&scene).is_err());
    scene.objects[0].position[0] = 0.0;
    scene.objects[0].scale[0] = 0.0;
    assert!(validate_scene(&scene).is_err());
    scene.objects[0].scale = [-1.0, 2.0, 0.5];
    validate_scene(&scene).unwrap();
    scene.objects[0].scale = [f32::MIN_POSITIVE; 3];
    let instance = SceneInstance::new(object_transform(&scene.objects[0]), [1.0; 4]);
    assert!(validate_instance(&instance, "part-0").is_err());
}
