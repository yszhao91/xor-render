//! 直接走资产前置纯函数，失败不会走后续纹理申请。
use super::*;
use crate::production::{RenderMeshAsset, RenderMeshLodLevel, RenderMeshVertex, RenderSubmesh};

fn asset(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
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
    }
}

fn chain() -> RenderMeshLodChain {
    RenderMeshLodChain {
        base_mesh_key: "base".into(),
        base_revision: 1,
        revision: 1,
        levels: vec![RenderMeshLodLevel {
            mesh_key: "low".into(),
            revision: 1,
            geometric_error_local: 0.1,
        }],
    }
}

#[test]
fn accepted_revision_collision_rejects_even_when_lod_disabled() {
    let old = chain();
    let mut changed = old.clone();
    changed.levels[0].geometric_error_local = 0.2;
    let snapshot = RenderAssetSnapshot {
        meshes: vec![asset("base"), asset("low")],
        mesh_lods: vec![changed],
        ..Default::default()
    };
    for enabled in [false, true] {
        assert!(plan_lods(std::slice::from_ref(&old), &snapshot, enabled).is_err());
    }
    assert_eq!(old.levels[0].geometric_error_local, 0.1);
}

#[test]
fn disabled_keeps_no_resolved_storage_but_validates_material_slots() {
    let mut snapshot = RenderAssetSnapshot {
        meshes: vec![asset("base"), asset("low")],
        mesh_lods: vec![chain()],
        ..Default::default()
    };
    assert!(plan_lods(&[], &snapshot, false).unwrap().is_empty());
    assert_eq!(
        plan_lods(&[], &snapshot, true).unwrap()["base"]
            .meshes()
            .len(),
        2
    );
    snapshot.meshes[1].submeshes[0].material_slot = 7;
    assert!(plan_lods(&[], &snapshot, false).is_err());
}

#[test]
fn current_missing_level_falls_back_to_actual_new_base_arc() {
    let snapshot = RenderAssetSnapshot {
        meshes: vec![asset("base")],
        mesh_lods: vec![chain()],
        ..Default::default()
    };
    let resolved = plan_lods(&[], &snapshot, true).unwrap();
    assert_eq!(resolved["base"].meshes().len(), 1);
    assert!(std::sync::Arc::ptr_eq(
        &resolved["base"].meshes()[0].vertices,
        &snapshot.meshes[0].vertices
    ));
}
