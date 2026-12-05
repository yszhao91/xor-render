//! 热层变更与来源/工具独立身份；不创建GPU或伪造上传完成。
use super::super::mesh::{PrimitiveMeshes, SceneMesh, build_scene};
use super::*;
use crate::{canvas_scene::CanvasLayerMask, production::CompiledMaterialLibrary};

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
        true,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(scene, &mesh, gizmo);
    (cache, mesh)
}

#[test]
fn full_and_delta_layer_only_reuse_pose_and_track_hidden_owner() {
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    hidden.visible = false;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("draw", CanvasSceneShape::Cube),
            hidden,
        ],
        ..Default::default()
    };
    let (cache, mesh) = capture(&scene, CanvasGizmoMode::Hidden);
    let old = mesh.instances[0];
    scene.objects[0].layers = CanvasLayerMask::from_bits(1 << 31);
    scene.objects[1].layers = CanvasLayerMask::NONE;
    for changes in [
        cache
            .plan_with_mesh(&scene, CanvasGizmoMode::Hidden, &mesh)
            .unwrap(),
        cache
            .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
            .unwrap(),
    ] {
        assert!(!changes.has_pose_changes && !changes.sources_remapped);
        assert!(changes.transforms.is_empty() && changes.materials.is_empty());
        assert_eq!(changes.metadata.len(), 2, "隐藏对象没有draw仍有规范owner写");
        assert_eq!(changes.writes.len(), 1);
        let next = changes.writes[0].1;
        assert_eq!(next.model, old.model);
        assert_eq!(next.normal, old.normal);
        assert_eq!(next.tint, old.tint);
        assert_eq!(next.layers(), 1 << 31);
        validate_instance(&next, "draw").unwrap();
    }
    assert_eq!(
        cache.records[1].state.layers, 1,
        "只读计划未提前提交CPU状态"
    );
}

#[test]
fn hidden_pose_and_full_source_remap_are_independent_of_draw_writes() {
    let mut a = CanvasSceneObject::new("hidden", CanvasSceneShape::Cube);
    a.visible = false;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![a, CanvasSceneObject::new("draw", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let (cache, mesh) = capture(&scene, CanvasGizmoMode::Hidden);
    scene.objects[0].position = [3.0, 2.0, 1.0];
    let delta = cache
        .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert!(delta.has_pose_changes);
    assert!(delta.writes.is_empty() && delta.transforms.is_empty());
    scene.objects[0].position = [0.0; 3];
    scene.objects.swap(0, 1);
    let full = cache
        .plan_with_mesh(&scene, CanvasGizmoMode::Hidden, &mesh)
        .unwrap();
    assert!(full.sources_remapped);
    assert!(!full.has_pose_changes);
}

#[test]
fn selected_gizmo_inherits_layer_without_position_change() {
    let mut object = CanvasSceneObject::new("selected", CanvasSceneShape::Cube);
    object.selected = true;
    object.layers = CanvasLayerMask::from_bits(1 << 31);
    object.lighting_layers = CanvasLayerMask::from_bits(5);
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let (cache, mesh) = capture(&scene, CanvasGizmoMode::Move);
    for (slot, _) in &mesh.gizmo_instances {
        assert_eq!(mesh.instances[*slot as usize].layers(), 1 << 31);
        assert_eq!(mesh.instances[*slot as usize].lighting_layers(), 5);
    }
    scene.objects[0].layers = CanvasLayerMask::NONE;
    scene.objects[0].lighting_layers = CanvasLayerMask::from_bits(1 << 31);
    let changes = cache
        .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Move, true, &mesh)
        .unwrap();
    assert!(!changes.has_pose_changes);
    assert_eq!(changes.metadata.len(), 2);
    for (slot, instance) in &changes.writes {
        assert_eq!(instance.model, mesh.instances[*slot as usize].model);
        assert_eq!(instance.layers(), 0);
        assert_eq!(instance.lighting_layers(), 1 << 31);
    }
    assert!(
        changes
            .metadata
            .iter()
            .any(|m| matches!(&m.owner, super::super::gpu_scene::ObjectKey::Gizmo(_)))
    );
}

#[test]
fn integer_mask_does_not_enter_float_validation_or_transform_table() {
    let base = SceneInstance::new(rcmg_core::Mat4::IDENTITY, [1.0; 4]);
    for bits in [0, 1 << 31, u32::MAX] {
        let instance = base.with_layers(bits).with_lighting_layers(bits);
        validate_instance(&instance, "mask").unwrap();
        assert_eq!(instance.model, base.model);
        assert_eq!(instance.normal, base.normal);
    }
    let mut invalid = base;
    invalid.layer_data[3] = 1;
    assert!(validate_instance(&invalid, "mask").is_err());
}

#[test]
fn selected_only_preserves_original_business_tint_and_storage_appearance() {
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("selected", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    let (cache, mesh) = capture(&scene, CanvasGizmoMode::Hidden);
    let old = mesh.instances[0];
    scene.objects[0].selected = true;
    let changes = cache
        .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert!(!changes.has_pose_changes);
    assert!(changes.transforms.is_empty());
    assert_eq!(changes.metadata.len(), 1);
    assert_eq!(changes.writes.len(), 1);
    let next = changes.writes[0].1;
    assert_eq!(old.tint, [1.0; 4]);
    assert_eq!(next.tint, old.tint);
    assert_eq!(next.interaction_flags(), 2);
    assert_eq!(
        bytemuck::bytes_of(&old.tint),
        bytemuck::bytes_of(&next.tint),
        "16B原始颜色逐字节不变；实际GPU上传合同另行观测"
    );
    assert_eq!(
        mesh.instances[0].interaction_flags(),
        0,
        "拒绝/Drop不提交旧CPU状态"
    );
}

#[test]
fn lighting_only_full_and_sparse_plans_keep_pose_and_no_draw_owners_until_commit() {
    let mut draw = CanvasSceneObject::new("draw", CanvasSceneShape::Cube);
    draw.selected = true;
    let mut hidden = CanvasSceneObject::new("hidden", CanvasSceneShape::Plane);
    hidden.visible = false;
    let mut proxy = CanvasSceneObject::new("proxy", CanvasSceneShape::Cube);
    proxy.renderable = false;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![draw, hidden, proxy],
        ..Default::default()
    };
    let before = scene.clone();
    let (mut cache, mesh) = capture(&scene, CanvasGizmoMode::Move);
    let old_capacity = cache.capacity_bytes();
    for (object, bits) in scene.objects.iter_mut().zip([0x80000003, 0, u32::MAX]) {
        object.lighting_layers = CanvasLayerMask::from_bits(bits);
    }
    let classification = before.changes_to(&scene);
    assert!(classification.mesh);
    assert!(!classification.lighting && !classification.camera);
    for changes in [
        cache
            .plan_with_mesh(&scene, CanvasGizmoMode::Move, &mesh)
            .unwrap(),
        cache
            .plan_delta_with_mesh(&scene, &[0, 1, 2], CanvasGizmoMode::Move, true, &mesh)
            .unwrap(),
    ] {
        assert!(!changes.has_pose_changes && !changes.sources_remapped);
        assert!(changes.transforms.is_empty() && changes.materials.is_empty());
        assert_eq!(
            changes.metadata.len(),
            4,
            "draw/hidden/proxy/Gizmo各有同域owner"
        );
        assert_eq!(changes.writes.len(), 2, "属性降级仍只需实际draw与工具行");
        for (slot, next) in &changes.writes {
            let old = mesh.instances[*slot as usize];
            assert_eq!(next.model, old.model);
            assert_eq!(next.normal, old.normal);
            assert_eq!(next.tint, old.tint);
            assert_eq!(next.layers(), old.layers());
            assert_eq!(next.lighting_layers(), 0x80000003);
        }
        for write in &changes.metadata {
            let expected = match &write.owner {
                super::super::gpu_scene::ObjectKey::Object(id) if id.as_ref() == "hidden" => 0,
                super::super::gpu_scene::ObjectKey::Object(id) if id.as_ref() == "proxy" => {
                    u32::MAX
                }
                _ => 0x80000003,
            };
            assert_eq!(write.lighting_layers, expected);
            assert_eq!(write.layers, 1, "光照层不覆盖camera层");
        }
    }
    assert!(
        cache
            .records
            .iter()
            .all(|record| record.state.lighting_layers == 1)
    );
    assert_eq!(
        cache.capacity_bytes(),
        old_capacity,
        "丢弃计划不发布缓存或容量"
    );
    let retry = cache
        .plan_delta_with_mesh(&scene, &[0, 1, 2], CanvasGizmoMode::Move, true, &mesh)
        .unwrap();
    cache.commit(retry);
    let stable = cache
        .plan_delta_with_mesh(&scene, &[0, 1, 2], CanvasGizmoMode::Move, true, &mesh)
        .unwrap();
    assert!(stable.metadata.is_empty() && stable.writes.is_empty());
    assert_eq!(cache.capacity_bytes(), old_capacity);
}
