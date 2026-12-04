use super::*;
use crate::production::{
    RenderMeshAsset, RenderMeshLodValidationError, RenderMeshVertex, RenderSubmesh,
};
use xor_asset::{AssetId, model_lod_directory::*};

fn mesh(id: u64, material: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        animation: None,
        uv1: None,
        key: format!("asset:{id:016x}"),
        revision: 2,
        vertices: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .map(|position| RenderMeshVertex {
                position,
                normal: [0.0, 0.0, 1.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [0.0; 2],
            })
            .into(),
        indices: vec![0, 1, 2].into(),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,

            tangent_tex_coord: 0,
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: Some(material.into()),
            edge_indices: None,
        }],
    }
}
fn directory() -> ModelLodDirectory {
    ModelLodDirectory {
        manifest: ModelLodManifest {
            schema_version: 1,
            revision: 1,
            material_binding: ModelLodMaterialBinding::BaseSlots,
            base: ModelLodReference {
                model_path: "base.glb".into(),
                import_revision: 2,
            },
            levels: vec![ModelLodLevel {
                model_path: "low.glb".into(),
                import_revision: 2,
                geometric_error_local: 0.0,
            }],
        },
        base_asset: Some(AssetId::from_u64(1)),
        level_assets: vec![Some(AssetId::from_u64(2))],
    }
}
fn prepare(
    base: &RenderMeshAsset,
    low: &RenderMeshAsset,
    directory: &ModelLodDirectory,
    ready: bool,
    previous: &[crate::production::RenderMeshLodChain],
) -> Result<ImportedModelLodBundle, ImportedModelLodError> {
    prepare_model_lods(
        &[
            ImportedModelLodSource {
                asset_id: AssetId::from_u64(1),
                mesh: base,
                ready: true,
            },
            ImportedModelLodSource {
                asset_id: AssetId::from_u64(2),
                mesh: low,
                ready,
            },
        ],
        &[ImportedModelLodDirectory {
            asset_id: AssetId::from_u64(3),
            directory,
        }],
        previous,
    )
}

#[test]
fn alias_reuses_exact_base_slot_semantics_and_leaves_normal_coarse_asset_unchanged() {
    let base = mesh(1, "base-wall");
    let low = mesh(2, "coarse-independent");
    let bundle = prepare(&base, &low, &directory(), true, &[]).unwrap();
    assert_eq!(bundle.statuses[0].state, ModelLodBindingState::Bound);
    assert_eq!(bundle.meshes[0].submeshes, base.submeshes);
    assert_eq!(
        low.submeshes[0].default_material.as_deref(),
        Some("coarse-independent")
    );
    assert!(std::sync::Arc::ptr_eq(
        &bundle.meshes[0].vertices,
        &low.vertices
    ));
    assert!(std::sync::Arc::ptr_eq(
        &bundle.meshes[0].indices,
        &low.indices
    ));
    assert_eq!(bundle.chains[0].base_mesh_key, base.key);
    assert_ne!(bundle.meshes[0].key, low.key);
}

#[test]
fn private_alias_preserves_coarse_feature_edges_without_inheriting_base_edges() {
    let mut base = mesh(1, "wall");
    let mut low = mesh(2, "other");
    base.submeshes[0].edge_indices = Some(vec![0, 1].into());
    low.submeshes[0].edge_indices = Some(vec![1, 2].into());
    let bundle = prepare(&base, &low, &directory(), true, &[]).unwrap();
    let edges = bundle.meshes[0].submeshes[0].edge_indices.as_ref().unwrap();
    assert_eq!(edges.as_ref(), &[1, 2]);
    assert!(std::sync::Arc::ptr_eq(
        edges,
        low.submeshes[0].edge_indices.as_ref().unwrap()
    ));
    assert_eq!(
        bundle.meshes[0].submeshes[0].default_material,
        base.submeshes[0].default_material
    );
}

#[test]
fn stale_not_ready_and_missing_all_fall_back_without_publishing_a_partial_chain() {
    let base = mesh(1, "wall");
    let low = mesh(2, "other");
    let mut value = directory();
    value.manifest.levels[0].import_revision = 3;
    let bundle = prepare(&base, &low, &value, true, &[]).unwrap();
    assert_eq!(
        bundle.statuses[0].state,
        ModelLodBindingState::StaleRevision
    );
    assert!(bundle.chains.is_empty() && bundle.meshes.is_empty());
    let bundle = prepare(&base, &low, &directory(), false, &[]).unwrap();
    assert_eq!(
        bundle.statuses[0].state,
        ModelLodBindingState::ModelNotReady
    );
    value = directory();
    value.level_assets[0] = None;
    assert_eq!(
        prepare(&base, &low, &value, true, &[]).unwrap().statuses[0].state,
        ModelLodBindingState::MissingModel
    );
}

#[test]
fn slot_mismatch_is_a_hard_rejection_and_does_not_rewrite_any_source() {
    let base = mesh(1, "wall");
    let mut low = mesh(2, "other");
    low.submeshes[0].material_slot = 1;
    assert!(matches!(
        prepare(&base, &low, &directory(), true, &[]),
        Err(ImportedModelLodError::Render(
            RenderMeshLodValidationError::MaterialLayoutMismatch
        ))
    ));
    assert_eq!(low.submeshes[0].material_slot, 1);
}

#[test]
fn same_chain_revision_cannot_absorb_a_new_source_revision_or_new_error() {
    let base = mesh(1, "wall");
    let low = mesh(2, "other");
    let previous = prepare(&base, &low, &directory(), true, &[]).unwrap();
    let mut next = directory();
    next.manifest.levels[0].geometric_error_local = 0.1;
    assert!(matches!(
        prepare(&base, &low, &next, true, &previous.chains),
        Err(ImportedModelLodError::Render(
            RenderMeshLodValidationError::RevisionCollision
        ))
    ));
    let mut low2 = low.clone();
    low2.revision = 3;
    next = directory();
    next.manifest.levels[0].import_revision = 3;
    assert!(matches!(
        prepare(&base, &low2, &next, true, &previous.chains),
        Err(ImportedModelLodError::Render(
            RenderMeshLodValidationError::RevisionCollision
        ))
    ));
    next.manifest.revision = 2;
    assert!(prepare(&base, &low2, &next, true, &previous.chains).is_ok());
}
