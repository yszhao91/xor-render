//! 未初始化的未来布局只能由完整计划描述；局部计划保持原结构验证。
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::scene::{
    instances::PersistentInstances,
    mesh::{PrimitiveMeshes, SceneMesh, build_scene},
};
use crate::production::CompiledMaterialLibrary;
use std::collections::HashMap;

fn fixture() -> (CanvasSceneSnapshot, SceneMesh, PersistentInstances) {
    let scene = CanvasSceneSnapshot {
        objects: (0..3)
            .map(|i| CanvasSceneObject::new(format!("preflight-{i}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    };
    let mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    (scene, mesh, cache)
}

#[test]
fn pose_delta_preserves_geometry_and_rejects_mirror_or_alpha_bucket_change() {
    let (mut scene, mesh, cache) = fixture();
    scene.objects[1].position = [4.0, 1.0, 2.0];
    let delta = cache
        .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert_eq!(delta.writes.len(), 1);
    assert_eq!(delta.prepared_transforms().count(), 1);
    assert_eq!(delta.writes[0].1.model[3], [4.0, 1.0, 2.0, 1.0]);
    scene.objects[1].scale[0] = -1.0;
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
    scene.objects[1].scale[0] = 1.0;
    scene.objects[1].material.inline_surface.double_sided = true;
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
    scene.objects[1].material.inline_surface.double_sided = false;
    scene.objects[1].material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
}

#[test]
fn source_reorder_requires_full_compatible_remap_before_next_sparse_delta() {
    let (mut scene, mesh, mut cache) = fixture();
    scene.objects.swap(0, 2);
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
            .is_none()
    );
    let full = cache.plan(&scene, CanvasGizmoMode::Hidden).unwrap();
    assert!(full.writes.is_empty());
    cache.commit(full);
    scene.objects[0].position[0] = 7.0;
    let delta = cache
        .plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    let draw = delta.writes[0].0 as usize;
    assert_eq!(
        mesh.instance_objects[draw].as_deref(),
        Some(scene.objects[0].id.as_str())
    );
    assert_eq!(delta.writes[0].1.model[3][0], 7.0);
}

#[test]
fn discarded_numeric_material_delta_does_not_publish_cached_surface() {
    let (mut scene, mesh, mut cache) = fixture();
    scene.objects[1].material.inline_surface.roughness = 0.137;
    let first = cache
        .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    let expected = first
        .materials
        .iter()
        .map(|(_, value)| value.signature())
        .collect::<Vec<_>>();
    assert_eq!(expected.len(), 1);
    drop(first);
    let retry = cache
        .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert_eq!(
        retry
            .materials
            .iter()
            .map(|(_, value)| value.signature())
            .collect::<Vec<_>>(),
        expected
    );
    cache.commit(retry);
    let stable = cache
        .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
        .unwrap();
    assert!(stable.materials.is_empty());
    assert!(stable.writes.is_empty());
}
