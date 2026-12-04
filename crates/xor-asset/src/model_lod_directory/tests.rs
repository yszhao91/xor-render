//! 作者元数据合同；不把这些CPU合同当作GPU或作者几何误差证明。
use super::*;
use crate::{AssetCatalogEntry, AssetCatalogSnapshot, AssetId, AssetKind};

fn manifest() -> ModelLodManifest {
    ModelLodManifest {
        schema_version: 1,
        revision: 1,
        material_binding: ModelLodMaterialBinding::BaseSlots,
        base: ModelLodReference {
            model_path: "models/base.glb".into(),
            import_revision: 2,
        },
        levels: vec![ModelLodLevel {
            model_path: "models/low.glb".into(),
            import_revision: 2,
            geometric_error_local: 0.0,
        }],
    }
}
fn catalog(paths: &[&str]) -> AssetCatalogSnapshot {
    AssetCatalogSnapshot {
        root: "project".into(),
        issues: Vec::new(),
        assets: paths
            .iter()
            .enumerate()
            .map(|(i, path)| AssetCatalogEntry {
                id: AssetId::from_u64(i as u64 + 1),
                name: path.to_string(),
                virtual_path: path.to_string(),
                source_path: path.into(),
                kind: AssetKind::Model,
                byte_len: 1,
                modified_unix_nanos: 0,
            })
            .collect(),
    }
}

#[test]
fn byte_limit_checks_exact_file_before_json_allocation() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mesh.meshlod");
    let bytes = serde_json::to_vec(&manifest()).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let exact = ModelLodDirectoryLimits {
        max_bytes: bytes.len() as u64,
        ..Default::default()
    };
    assert!(load_model_lod_manifest(&path, exact).is_ok());
    assert_eq!(
        load_model_lod_manifest(
            &path,
            ModelLodDirectoryLimits {
                max_bytes: exact.max_bytes - 1,
                ..exact
            }
        )
        .unwrap_err(),
        ModelLodDirectoryError::Capacity
    );
}

#[test]
fn path_and_level_limits_have_closed_boundaries() {
    let mut value = manifest();
    let limits = ModelLodDirectoryLimits {
        max_levels: 1,
        max_path_bytes: 15,
        ..Default::default()
    };
    value.base.model_path = "01234567890.glb".into();
    assert!(value.validate(limits).is_ok());
    assert_eq!(
        value.validate(ModelLodDirectoryLimits {
            max_levels: 0,
            ..limits
        }),
        Err(ModelLodDirectoryError::Capacity)
    );
    value.base.model_path.insert(0, 'x');
    assert_eq!(
        value.validate(ModelLodDirectoryLimits {
            max_path_bytes: 15,
            ..limits
        }),
        Err(ModelLodDirectoryError::Path)
    );
}

#[test]
fn traversal_windows_aliases_and_absolute_paths_are_rejected() {
    for path in [
        "/a.glb",
        "C:/a.glb",
        "a//b.glb",
        "a/../b.glb",
        "./a.glb",
        "a /b.glb",
        "a./b.glb",
        "a\0.glb",
    ] {
        let mut value = manifest();
        value.base.model_path = path.into();
        assert_eq!(
            value.validate(Default::default()),
            Err(ModelLodDirectoryError::Path),
            "{path:?}"
        );
    }
}

#[test]
fn finite_nonnegative_ordered_error_and_nonzero_versions_are_required() {
    for error in [f32::NAN, f32::INFINITY, -1.0] {
        let mut value = manifest();
        value.levels[0].geometric_error_local = error;
        assert_eq!(
            value.validate(Default::default()),
            Err(ModelLodDirectoryError::Metric)
        );
    }
    let mut value = manifest();
    value.levels[0].geometric_error_local = 1.0;
    value.levels.push(ModelLodLevel {
        model_path: "other.glb".into(),
        import_revision: 2,
        geometric_error_local: 0.5,
    });
    assert_eq!(
        value.validate(Default::default()),
        Err(ModelLodDirectoryError::Metric)
    );
    value = manifest();
    value.base.import_revision = 0;
    assert_eq!(
        value.validate(Default::default()),
        Err(ModelLodDirectoryError::Revision)
    );
}

#[test]
fn duplicate_reference_and_unknown_schema_reject_without_resolution() {
    let mut value = manifest();
    value.levels[0].model_path = "MODELS\\BASE.GLB".into();
    assert_eq!(
        value.validate(Default::default()),
        Err(ModelLodDirectoryError::DuplicateReference)
    );
    value = manifest();
    value.schema_version = 2;
    assert_eq!(
        value.validate(Default::default()),
        Err(ModelLodDirectoryError::Schema)
    );
}

#[test]
fn author_revision_preserves_bits_and_semantic_path_identity() {
    let original = manifest();
    let mut next = original.clone();
    next.levels[0].model_path = "MODELS\\LOW.GLB".into();
    assert!(next.validate_transition(&original).is_ok());
    next.levels[0].geometric_error_local = -0.0;
    assert_eq!(
        next.validate_transition(&original),
        Err(ModelLodDirectoryError::RevisionCollision)
    );
    next.revision = 2;
    assert!(next.validate_transition(&original).is_ok());
    assert_eq!(
        original.validate_transition(&next),
        Err(ModelLodDirectoryError::RevisionRegression)
    );
}

#[test]
fn missing_references_remain_explicit_and_never_guess_asset_ids() {
    let paths = ModelLodPathCatalog::new(&catalog(&["models/base.glb"])).unwrap();
    let directory = paths.resolve(manifest(), Default::default()).unwrap();
    assert_eq!(directory.base_asset, Some(AssetId::from_u64(1)));
    assert_eq!(directory.level_assets, [None]);
    assert_eq!(directory.dependencies(), [AssetId::from_u64(1)]);
}

#[test]
fn ambiguous_catalog_and_unsupported_model_are_distinct_errors() {
    assert!(matches!(
        ModelLodPathCatalog::new(&catalog(&["models/base.glb", "MODELS/BASE.GLB"])),
        Err(ModelLodDirectoryError::AmbiguousCatalog)
    ));
    let paths = ModelLodPathCatalog::new(&catalog(&[])).unwrap();
    let mut value = manifest();
    value.base.model_path = "mesh.fbx".into();
    assert_eq!(
        paths.resolve(value, Default::default()).unwrap_err(),
        ModelLodDirectoryError::UnsupportedModel
    );
}

#[test]
fn unknown_material_mode_and_unknown_json_fields_are_not_silently_ignored() {
    let mut value = serde_json::to_value(manifest()).unwrap();
    value["material_binding"] = "coarse_materials".into();
    assert!(serde_json::from_value::<ModelLodManifest>(value).is_err());
    let mut value = serde_json::to_value(manifest()).unwrap();
    value["distance"] = 1.0.into();
    assert!(serde_json::from_value::<ModelLodManifest>(value).is_err());
}
