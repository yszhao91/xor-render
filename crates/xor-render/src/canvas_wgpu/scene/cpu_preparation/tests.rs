//! 原builder内容/分页与联合额度合同；不把CPU模拟当GPU完成。
use super::*;
use crate::{
    canvas_scene::*,
    canvas_wgpu::{CanvasRenderError, scene::mesh::*},
    production::CompiledMaterialLibrary,
};
use std::{collections::HashMap, sync::atomic::AtomicBool};
fn scene() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("sphere", CanvasSceneShape::Sphere),
            CanvasSceneObject::new("cube", CanvasSceneShape::Cube),
        ],
        ..Default::default()
    }
}
fn build(
    scene: &CanvasSceneSnapshot,
    cancel: Option<&AtomicBool>,
    joint: Option<u64>,
) -> Result<SceneMesh, CanvasRenderError> {
    with_mode(scene, cancel, joint, CanvasGizmoMode::Hidden)
}
fn with_mode(
    scene: &CanvasSceneSnapshot,
    cancel: Option<&AtomicBool>,
    joint: Option<u64>,
    mode: CanvasGizmoMode,
) -> Result<SceneMesh, CanvasRenderError> {
    build_scene_with_lightmaps::<false>(
        scene,
        mode,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            meshes: &HashMap::new(),
            terrains: &HashMap::new(),
            controls: &HashMap::new(),
            lods: &HashMap::new(),
            max_buffer_size: 1 << 20,
            geometry_page_bytes: 4096,
            geometry_prepare_limit_bytes: 1 << 20,
            lod_enabled: false,
            cancel,
            joint_cpu_limit: joint,
        },
        &CompiledMaterialLibrary::default(),
        true,
        None,
    )
}
#[test]
fn scene_cpu_preparation_worker_types_are_send_without_renderer_or_world_locks() {
    fn send<T: Send>() {}
    fn sync<T: Sync>() {}
    send::<PreparedSceneCpu>();
    send::<SceneCpuProfile>();
    sync::<SceneCpuProfile>();
}
#[test]
fn scene_cpu_preparation_borrowed_cancel_keeps_original_topology_pages_and_capacity() {
    let scene = scene();
    let a = build(&scene, None, None).unwrap();
    let b = build(&scene, Some(&AtomicBool::new(false)), Some(1 << 20)).unwrap();
    assert_eq!(a.vertices, b.vertices);
    assert_eq!(a.indices, b.indices);
    assert_eq!(a.instances, b.instances);
    assert_eq!(
        a.geometry_page_cpu_capacity_bytes,
        b.geometry_page_cpu_capacity_bytes
    );
    assert_eq!(a.geometry_pages.len(), b.geometry_pages.len());
    for (a, b) in a.geometry_pages.iter().zip(&b.geometry_pages) {
        assert_eq!(a.vertices, b.vertices);
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.source_vertices, b.source_vertices);
    }
    for (a, b) in a.base_bins.iter().zip(&b.base_bins) {
        assert_eq!(a.base_batch, b.base_batch);
        assert_eq!(a.geometry, b.geometry);
    }
    assert!(matches!(
        build(&scene, Some(&AtomicBool::new(true)), Some(1 << 20)),
        Err(CanvasRenderError::SceneCpuPreparationCancelled)
    ));
}
#[test]
fn scene_cpu_preparation_old_logical_and_packed_candidate_share_one_finite_quota() {
    let primitives = PrimitiveMeshes::new();
    let old = build(&scene(), None, None).unwrap();
    let actual = budget::mesh_bytes(&old);
    let limit =
        primitives.capacity_bytes() + std::mem::size_of::<profile::Owner>() as u64 + actual * 2 - 1;
    let (account, primitive) = budget::initial(limit, &primitives).unwrap();
    let mut reservation = account.reserve(actual).unwrap();
    let retained = reservation.lease(actual).unwrap();
    drop(reservation);
    let before = account.used_bytes();
    assert!(account.reserve(actual).is_err());
    assert_eq!(account.used_bytes(), before);
    assert_eq!(
        old.vertices.len(),
        build(&scene(), None, None).unwrap().vertices.len(),
        "拒绝不清旧逻辑/物理源"
    );
    drop(retained);
    let reserve = account.reserve(actual).unwrap();
    drop(reserve);
    drop(primitive);
    assert_eq!(account.used_bytes(), 0);
}

#[test]
fn scene_cpu_preparation_original_full_validator_keeps_bad_some_and_returns_same_material_library()
{
    let scene = scene();
    let assets = crate::production::RenderAssetSnapshot::default();
    let library =
        crate::production::validate_render_scene_assets_prepared(&scene, &assets).unwrap();
    assert!(crate::production::validate_render_scene_assets(&scene, &assets).is_ok());
    assert_eq!(library.len(), 0);
    let mut bad = assets;
    bad.textures.push(crate::production::RenderTextureAsset {
        key: "bad".into(),
        revision: 1,
        srgb: false,
        mip_provenance: None,
        mips: vec![],
        cooked_bc7: None,
    });
    assert!(crate::production::validate_render_scene_assets_prepared(&scene, &bad).is_err());
    assert!(crate::production::validate_render_scene_assets(&scene, &bad).is_err());
}

#[test]
fn scene_cpu_preparation_selection_updates_tool_without_repacking_pages() {
    let mut scene = scene();
    let mode = CanvasGizmoMode::Move;
    let mesh = with_mode(&scene, None, Some(1 << 20), mode).unwrap();
    let mut cache = super::super::instances::PersistentInstances::default();
    cache.capture(&scene, &mesh, mode);
    assert_eq!(mesh.gizmo_instances.len(), 2);
    let tool = mesh.gizmo_instances[0].0;
    assert_eq!(mesh.instances[tool as usize].layers(), 0);
    for selected in [true, false] {
        scene.objects[0].selected = selected;
        let changes = cache
            .plan_with_mesh(&scene, mode, &mesh)
            .expect("选择不重建几何");
        let row = changes.writes.iter().find(|(i, _)| *i == tool).unwrap();
        assert_eq!(row.1.layers() != 0, selected);
        cache.commit(changes);
    }
}
