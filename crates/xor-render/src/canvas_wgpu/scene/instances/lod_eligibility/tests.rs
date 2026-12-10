//! 使用真实多层SceneMesh捕获兼容记录；不以手造tracked flag证明快路径。
use super::super::*;
use crate::canvas_wgpu::scene::mesh::{
    build_scene_with_assets, PrimitiveMeshes, SceneMeshAssetView,
};
use crate::production::{
    CompiledMaterialLibrary, MeshLodAssetCatalog, RenderMeshAsset, RenderMeshLodChain,
    RenderMeshLodLevel, RenderMeshVertex, RenderSubmesh,
};

#[test]
fn optical_presence_changes_require_full_but_extended_values_remain_numeric_delta() {
    for old in 0..3 {
        let mut object = CanvasSceneObject::new("optics-class", CanvasSceneShape::Cube);
        if old == 1 {
            object.material.inline_surface.ior = Some(1.5);
        }
        if old == 2 {
            object.material.inline_surface.specular = Some(Default::default());
        }
        let source = CanvasSceneSnapshot {
            objects: vec![object],
            ..Default::default()
        };
        let mesh = super::super::super::mesh::build_scene(
            &source,
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            true,
        );
        let mut cache = PersistentInstances::default();
        cache.capture(&source, &mesh, CanvasGizmoMode::Hidden);
        for new in 0..3 {
            let mut scene = source.clone();
            scene.objects[0].material.inline_surface.ior = (new == 1).then_some(2.1);
            scene.objects[0].material.inline_surface.specular = (new == 2).then(Default::default);
            let changes =
                cache.plan_delta_with_mesh(&scene, &[0], CanvasGizmoMode::Hidden, true, &mesh);
            assert_eq!(
                changes.is_some(),
                (old != 0) == (new != 0),
                "old={old} new={new}"
            );
        }
    }
}

fn capture(unlit: bool, lod: bool) -> (CanvasSceneSnapshot, PersistentInstances) {
    let mut object = CanvasSceneObject::new("wall", CanvasSceneShape::Cube);
    object.mesh_asset = Some("base".into());
    object.material.inline_surface.unlit = unlit;
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let base = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "base".into(),
        revision: 1,
        vertices: [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            })
            .into(),
        indices: vec![0, 1, 2].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: None,
        }],
    };
    let low = RenderMeshAsset {
        uv1: None,
        key: "low".into(),
        ..base.clone()
    };
    let meshes = [base, low];
    let chains = [RenderMeshLodChain {
        base_mesh_key: "base".into(),
        base_revision: 1,
        revision: 1,
        levels: vec![RenderMeshLodLevel {
            mesh_key: "low".into(),
            revision: 1,
            geometric_error_local: 0.1,
        }],
    }];
    let resolved = MeshLodAssetCatalog::new(&meshes, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    let lods = HashMap::from([("base".into(), resolved)]);
    let assets = meshes.into_iter().map(|m| (m.key.clone(), m)).collect();
    let mesh = build_scene_with_assets(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        SceneMeshAssetView {
            terrains: &std::collections::HashMap::new(),
            controls: &std::collections::HashMap::new(),
            meshes: &assets,
            lods: &lods,
            max_buffer_size: u64::MAX,
            geometry_page_bytes: 16 * 1024 * 1024,
            geometry_prepare_limit_bytes: u64::MAX,
            lod_enabled: lod,
            cancel: None,
            joint_cpu_limit: None,
        },
        &CompiledMaterialLibrary::default(),
        true,
    )
    .unwrap();
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    (scene, cache)
}

#[test]
fn inline_unlit_both_directions_require_full_when_multi_level_is_present() {
    for old in [false, true] {
        let (mut scene, cache) = capture(old, true);
        assert!(cache.records[0].lod_eligibility_tracked);
        scene.objects[0].material.inline_surface.unlit = !old;
        assert!(cache
            .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
            .is_none());
        assert!(cache.plan(&scene, CanvasGizmoMode::Hidden).is_none());
    }
}

#[test]
fn ordinary_numeric_pose_and_interaction_changes_keep_delta() {
    let (mut scene, mut cache) = capture(false, true);
    scene.objects[0].position = [3.0, 2.0, 1.0];
    scene.objects[0].material.inline_surface.roughness = 0.23;
    scene.objects[0].selected = true;
    scene.objects[0].hovered = true;
    let plan = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert_eq!(plan.writes.len(), 1);
    assert_eq!(plan.materials.len(), 1);
    assert!(cache.records[0].lod_eligibility_tracked);
    cache.commit(plan);
    assert!(cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap()
        .writes
        .is_empty());
    assert!(cache
        .plan(&scene, CanvasGizmoMode::Hidden)
        .unwrap()
        .writes
        .is_empty());
}

#[test]
fn disabled_lod_unlit_change_remains_existing_numeric_delta() {
    let (mut scene, cache) = capture(false, false);
    assert!(!cache.records[0].lod_eligibility_tracked);
    scene.objects[0].material.inline_surface.unlit = true;
    let plan = cache
        .plan_delta(&scene, &[0], CanvasGizmoMode::Hidden, true)
        .unwrap();
    assert!(plan.writes.is_empty());
    assert_eq!(plan.materials.len(), 1);
}
