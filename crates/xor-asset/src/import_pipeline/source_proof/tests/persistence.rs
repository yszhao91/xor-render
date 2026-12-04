//! 稳定修订、外源冷失效与持久失败不得发布业务状态。
use super::fixture::*;
use crate::import_pipeline::*;
use std::{fs, sync::Arc};

#[test]
fn source_proof_cook_restores_stable_revision_and_tracks_uncatalogued_external_changes() {
    let f = Fixture::new();
    let pipeline = f.pipeline(Behavior::Stable);
    let first = f.cook(&pipeline).unwrap();
    assert_eq!(first.data, b"mainexternal");
    assert_eq!(f.cook(&pipeline).unwrap().version, first.version);
    let proof = first.source_proof.unwrap();
    assert_eq!(proof.main.project_path, "models/source.proof");
    assert_eq!(proof.external[0].project_path, "shared.bin");
    assert_eq!(
        pipeline.stored_source_proof(&f.id, &f.main).unwrap(),
        Some(proof.clone())
    );
    assert_eq!(
        pipeline
            .stored_cook_profile(&f.id, &f.main)
            .unwrap()
            .as_deref(),
        Some("source-test/1")
    );
    let bytes = fs::read(f.metadata()).unwrap();
    assert!(!String::from_utf8(bytes)
        .unwrap()
        .contains(f.root.path().to_str().unwrap()));
    drop(pipeline);
    let pipeline = f.pipeline(Behavior::Stable);
    assert_eq!(
        pipeline.restored_version_for_source(&f.id, &f.main),
        Some(first.version)
    );
    assert!(pipeline
        .verify_stored_source_proof(&f.id, &f.main, 4096)
        .unwrap());
    assert_eq!(pipeline.source_parents("shared.bin").unwrap(), vec![f.id]);
    assert!(pipeline.stale_source_dependents(4096).unwrap().is_empty());
    fs::write(f.root.path().join("shared.bin"), b"modified").unwrap();
    assert_eq!(pipeline.restored_version_for_source(&f.id, &f.main), None);
    assert_eq!(pipeline.stale_source_dependents(4096).unwrap(), vec![f.id]);
    let changed = f.cook(&pipeline).unwrap();
    assert_eq!(changed.version.get(), first.version.get() + 1);
    let persisted = fs::read(f.metadata()).unwrap();
    fs::remove_file(f.root.path().join("shared.bin")).unwrap();
    assert_eq!(pipeline.stale_source_dependents(4096).unwrap(), vec![f.id]);
    assert!(pipeline
        .verify_stored_source_proof(&f.id, &f.main, 4096)
        .is_err());
    assert!(f.cook(&pipeline).is_err());
    assert_eq!(pipeline.get_version(&f.id), Some(changed.version));
    assert_eq!(fs::read(f.metadata()).unwrap(), persisted);
    fs::remove_file(&f.main).unwrap();
    assert!(pipeline.stale_source_dependents(4096).unwrap().is_empty());
}

#[test]
fn source_proof_metadata_failure_rolls_back_owners_and_legacy_none_remains_compatible() {
    let f = Fixture::new();
    let pipeline = f.pipeline(Behavior::Stable);
    let first = f.cook(&pipeline).unwrap();
    let old_proof = first.source_proof.unwrap();
    let old_dependencies = pipeline.get_dependencies(&f.id);
    let original = fs::read(f.metadata()).unwrap();
    fs::remove_file(f.metadata()).unwrap();
    fs::create_dir(f.metadata()).unwrap();
    fs::write(f.root.path().join("shared.bin"), b"modified").unwrap();
    assert!(f.cook(&pipeline).is_err());
    assert_eq!(pipeline.get_version(&f.id), Some(first.version));
    assert_eq!(pipeline.get_dependencies(&f.id), old_dependencies);
    assert_eq!(
        pipeline.stored_source_proof(&f.id, &f.main).unwrap(),
        Some(old_proof)
    );
    assert!(pipeline.forget(&f.id).is_err());
    assert!(pipeline.clear_cache().is_err());
    assert_eq!(pipeline.get_version(&f.id), Some(first.version));
    fs::remove_dir(f.metadata()).unwrap();
    fs::write(f.metadata(), original).unwrap();
    assert_eq!(
        f.cook(&pipeline).unwrap().version.get(),
        first.version.get() + 1
    );

    // 旧Importer无proof：原字段/receipt域保留，后来注册required importer不能恢复旧成功。
    struct Legacy;
    impl AssetImporter for Legacy {
        fn extensions(&self) -> &[&str] {
            &["proof"]
        }
        fn import(
            &self,
            path: &std::path::Path,
            _: &ImportOptions,
        ) -> xor_base::XorResult<(Vec<u8>, Vec<AssetId>)> {
            Ok((fs::read(path).unwrap(), Vec::new()))
        }
    }
    let legacy = Fixture::new();
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(legacy.root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(Legacy));
    let result = legacy.cook(&pipeline).unwrap();
    assert!(result.source_proof.is_none());
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(legacy.metadata()).unwrap()).unwrap();
    assert!(json["records"][0].get("source_proof").is_none());
    assert!(json["records"][0].get("cook_profile").is_none());
    assert!(json["records"][0]["content_hash"]
        .as_str()
        .unwrap()
        .starts_with("cook-v1:"));
    pipeline.register_importer(Arc::new(SourceImporter(Behavior::Stable)));
    assert_eq!(
        pipeline.restored_version_for_source(&legacy.id, &legacy.main),
        None
    );
    let upgraded = legacy.cook(&pipeline).unwrap();
    assert_eq!(upgraded.version.get(), result.version.get() + 1);
    assert_eq!(legacy.cook(&pipeline).unwrap().version, upgraded.version);
}
