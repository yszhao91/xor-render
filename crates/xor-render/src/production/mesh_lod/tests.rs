//! 显式链解析合同；仅 CPU 资产事实，不证明实际 GPU 选层。
use super::*;
use crate::production::{RenderMeshAsset, RenderMeshVertex, RenderSubmesh};
use std::sync::Arc;

fn mesh(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: key.into(),
        revision: 1,
        vertices: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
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
            material_slot: 2,
            default_material: Some("wall".into()),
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
fn valid_chain_keeps_shared_geometry_and_union_of_all_levels() {
    let base = mesh("base");
    let mut low = mesh("low");
    Arc::make_mut(&mut low.vertices)[0].position = [-0.2, -0.1, 0.5];
    let meshes = [base, low];
    let chains = [chain()];
    let result = MeshLodAssetCatalog::new(&meshes, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    assert_eq!(result.local_minimum, [-0.2, -0.1, 0.0]);
    assert_eq!(result.local_maximum, [1.0, 1.0, 0.5]);
    assert_eq!(result.geometric_errors, [0.0, 0.1]);
    assert_eq!(result.fallback, None);
    for (original, resolved) in meshes.iter().zip(&result.meshes) {
        assert!(Arc::ptr_eq(&original.vertices, &resolved.vertices));
        assert!(Arc::ptr_eq(&original.indices, &resolved.indices));
    }
}

#[test]
fn missing_chain_or_one_level_and_stale_revision_keep_only_base() {
    let meshes = [mesh("base")];
    let absent = MeshLodAssetCatalog::new(&meshes, &[]).unwrap();
    assert_eq!(
        absent.resolve("base").unwrap().unwrap().fallback,
        Some(MeshLodFallback::MissingChain)
    );
    assert!(absent.resolve("missing-base").unwrap().is_none());
    let chains = [chain()];
    let missing = MeshLodAssetCatalog::new(&meshes, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    assert_eq!(missing.meshes.len(), 1);
    assert_eq!(missing.fallback, Some(MeshLodFallback::MissingMesh));
    let mut stale = chain();
    stale.base_revision = 2;
    let stale_chains = [stale];
    assert_eq!(
        MeshLodAssetCatalog::new(&meshes, &stale_chains)
            .unwrap()
            .resolve("base")
            .unwrap()
            .unwrap()
            .fallback,
        Some(MeshLodFallback::RevisionMismatch)
    );
    let mut low = mesh("low");
    low.revision = 2;
    let all = [mesh("base"), low];
    assert_eq!(
        MeshLodAssetCatalog::new(&all, &chains)
            .unwrap()
            .resolve("base")
            .unwrap()
            .unwrap()
            .fallback,
        Some(MeshLodFallback::RevisionMismatch)
    );
}

#[test]
fn exact_zero_error_is_valid_but_nonfinite_negative_or_unordered_are_not() {
    let mut valid = chain();
    valid.levels[0].geometric_error_local = 0.0;
    valid.validate().unwrap();
    for value in [f32::NAN, f32::INFINITY, -1.0] {
        let mut invalid = valid.clone();
        invalid.levels[0].geometric_error_local = value;
        assert_eq!(
            invalid.validate(),
            Err(RenderMeshLodValidationError::InvalidMetric)
        );
    }
    let mut invalid = chain();
    invalid.levels.push(RenderMeshLodLevel {
        mesh_key: "lower".into(),
        revision: 1,
        geometric_error_local: 0.05,
    });
    assert_eq!(
        invalid.validate(),
        Err(RenderMeshLodValidationError::UnorderedMetric)
    );
    invalid.levels[1].geometric_error_local = 0.1;
    invalid.validate().unwrap();
}

#[test]
fn duplicate_keys_chains_and_repeated_levels_are_rejected() {
    let meshes = [mesh("base"), mesh("base")];
    assert!(matches!(
        MeshLodAssetCatalog::new(&meshes, &[]),
        Err(RenderMeshLodValidationError::DuplicateMeshKey)
    ));
    let meshes = [mesh("base")];
    let chains = [chain(), chain()];
    assert!(matches!(
        MeshLodAssetCatalog::new(&meshes, &chains),
        Err(RenderMeshLodValidationError::DuplicateBaseChain)
    ));
    let mut invalid = chain();
    invalid.levels[0].mesh_key = "base".into();
    assert_eq!(
        invalid.validate(),
        Err(RenderMeshLodValidationError::DuplicateLevel)
    );
}

#[test]
fn slots_defaults_and_submesh_count_must_match_even_with_different_geometry() {
    let chains = [chain()];
    for change in 0..3 {
        let mut low = mesh("low");
        match change {
            0 => low.submeshes[0].material_slot = 3,
            1 => low.submeshes[0].default_material = None,
            _ => {
                low.indices = vec![0, 1, 2, 2, 1, 0].into();
                low.submeshes.push(low.submeshes[0].clone());
                low.submeshes[1].index_start = 3;
            }
        }
        let meshes = [mesh("base"), low];
        assert!(matches!(
            MeshLodAssetCatalog::new(&meshes, &chains)
                .unwrap()
                .resolve("base"),
            Err(RenderMeshLodValidationError::MaterialLayoutMismatch)
        ));
    }
}

#[test]
fn invalid_mesh_and_invalid_metadata_do_not_become_silent_missing_fallback() {
    let mut low = mesh("low");
    low.indices = vec![0, 1, 7].into();
    let meshes = [mesh("base"), low];
    let chains = [chain()];
    assert!(matches!(
        MeshLodAssetCatalog::new(&meshes, &chains)
            .unwrap()
            .resolve("base"),
        Err(RenderMeshLodValidationError::InvalidMesh)
    ));
    let mut invalid = chain();
    invalid.levels[0].geometric_error_local = f32::NAN;
    assert!(matches!(
        MeshLodAssetCatalog::new(&[], &[invalid]),
        Err(RenderMeshLodValidationError::InvalidMetric)
    ));
}

#[test]
fn authored_chain_roundtrips_separately_from_old_mesh_cook_format() {
    let original = chain();
    let encoded = serde_json::to_string(&original).unwrap();
    assert_eq!(
        serde_json::from_str::<RenderMeshLodChain>(&encoded).unwrap(),
        original
    );
}

#[test]
fn same_ordered_multiple_submeshes_preserve_material_routes() {
    let mut base = mesh("base");
    base.indices = vec![0, 1, 2, 2, 1, 0].into();
    base.submeshes.push(RenderSubmesh {
        primitive: Default::default(),
        volume_transform: None,
        uv1_available: false,

        tangent_tex_coord: 0,
        edge_indices: None,
        index_start: 3,
        index_count: 3,
        material_slot: 5,
        default_material: Some("roof".into()),
    });
    let mut low = base.clone();
    low.key = "low".into();
    low.indices = vec![0, 2, 1, 1, 2, 0].into();
    let meshes = [base, low];
    let chains = [chain()];
    let result = MeshLodAssetCatalog::new(&meshes, &chains)
        .unwrap()
        .resolve("base")
        .unwrap()
        .unwrap();
    assert!(result.meshes.iter().all(|mesh| mesh.submeshes.len() == 2));
    for mesh in &result.meshes {
        assert_eq!(mesh.submeshes[0].material_slot, 2);
        assert_eq!(mesh.submeshes[1].material_slot, 5);
        assert_eq!(mesh.submeshes[1].default_material.as_deref(), Some("roof"));
    }
}

#[test]
fn same_chain_revision_collision_is_rejected_and_new_revision_can_replace() {
    let previous = chain();
    let mut changed = previous.clone();
    changed.levels[0].geometric_error_local = 0.2;
    assert_eq!(
        validate_lod_chain_identities(std::slice::from_ref(&previous), &[changed.clone()]),
        Err(RenderMeshLodValidationError::RevisionCollision)
    );
    changed.revision = 2;
    validate_lod_chain_identities(&[previous], &[changed]).unwrap();
}

#[test]
fn signed_zero_and_reference_order_remain_part_of_authored_content_identity() {
    let mut plus = chain();
    plus.levels[0].geometric_error_local = 0.0;
    let mut minus = plus.clone();
    minus.levels[0].geometric_error_local = -0.0;
    assert_ne!(plus, minus);
    assert_ne!(plus.content_id(), minus.content_id());
    assert_eq!(
        validate_lod_chain_identities(&[plus.clone()], &[minus]),
        Err(RenderMeshLodValidationError::RevisionCollision)
    );
    let mut moved = plus.clone();
    moved.levels[0].mesh_key = "another".into();
    assert_ne!(plus.content_id(), moved.content_id());
    let mut revised = plus.clone();
    revised.levels[0].revision += 1;
    assert_ne!(plus.content_id(), revised.content_id());
    let mut new_version = plus.clone();
    new_version.revision += 1;
    assert_eq!(plus.content_id(), new_version.content_id());
}
