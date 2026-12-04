//! 真实PersistentInstances计划对照重新装配，不手造future分类旗标。
use super::*;
use crate::canvas_scene::{
    CanvasGizmoMode, CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot,
};
use crate::canvas_wgpu::scene::{
    instances::PersistentInstances,
    mesh::{PrimitiveMeshes, build_scene},
};
use crate::production::CompiledMaterialLibrary;
use std::collections::HashMap;

fn build(scene: &CanvasSceneSnapshot, gizmo: CanvasGizmoMode) -> SceneMesh {
    build_scene(
        scene,
        gizmo,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        false,
    )
}

fn scene(count: usize) -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..count)
            .map(|i| CanvasSceneObject::new(format!("wall-{i}"), CanvasSceneShape::Cube))
            .collect(),
        ..Default::default()
    }
}

fn compare(
    old: &CanvasSceneSnapshot,
    next: &CanvasSceneSnapshot,
    indices: &[usize],
    gizmo: CanvasGizmoMode,
) {
    let mesh = build(old, gizmo);
    let original = mesh.edge_tones;
    let mut cache = PersistentInstances::default();
    cache.capture(old, &mesh, gizmo);
    let changes = cache
        .plan_delta_with_mesh(next, indices, gizmo, true, &mesh)
        .unwrap();
    let expected = build(next, gizmo);
    assert_eq!(
        future_edge_tones(&mesh, &changes.writes),
        expected.edge_tones
    );
    assert_eq!(
        edge_state(future_edge_tones(&mesh, &changes.writes)),
        [expected.edges_share_tone(), expected.has_highlight_edges()]
    );
    assert_eq!(mesh.edge_tones, original, "纯分类不能在预算拒绝前提交缓存");
    if gizmo == CanvasGizmoMode::Hidden {
        let full = cache.plan(next, gizmo).unwrap();
        assert_eq!(
            edge_state(future_edge_tones(&mesh, &full.writes)),
            [expected.edges_share_tone(), expected.has_highlight_edges()]
        );
    }
}

#[test]
fn uniform_to_mixed_is_disabled_in_same_delta_and_full_instances_frame() {
    let old = scene(3);
    let mut next = old.clone();
    next.objects[0].selected = true;
    assert!(build(&old, CanvasGizmoMode::Hidden).edges_share_tone());
    assert!(!build(&next, CanvasGizmoMode::Hidden).edges_share_tone());
    compare(&old, &next, &[0], CanvasGizmoMode::Hidden);
}

#[test]
fn mixed_to_uniform_is_enabled_without_waiting_for_next_clean_frame() {
    let mut old = scene(3);
    old.objects[0].selected = true;
    let mut next = old.clone();
    next.objects[0].selected = false;
    compare(&old, &next, &[0], CanvasGizmoMode::Hidden);
}

#[test]
fn selection_precedence_and_multiple_sparse_writes_match_main_predicate() {
    let old = scene(4);
    let mut next = old.clone();
    for object in &mut next.objects {
        object.selected = true;
        object.hovered = true;
    }
    compare(&old, &next, &[0, 1, 2, 3], CanvasGizmoMode::Hidden);
    compare(&next, &next, &[], CanvasGizmoMode::Hidden);
    // 两端同为单色；不能用share=true替代highlight末值，旧Count必须同帧重新计算。
    assert!(!build(&old, CanvasGizmoMode::Hidden).has_highlight_edges());
    assert!(build(&next, CanvasGizmoMode::Hidden).has_highlight_edges());
    compare(&next, &old, &[0, 1, 2, 3], CanvasGizmoMode::Hidden);
}

#[test]
fn world_gizmo_write_does_not_add_false_source_tone() {
    let mut old = scene(1);
    old.objects[0].selected = true;
    let mut next = old.clone();
    next.objects[0].position = [3.0, 2.0, 1.0];
    compare(&old, &next, &[0], CanvasGizmoMode::Move);
    assert!(build(&next, CanvasGizmoMode::Move).edges_share_tone());
}
