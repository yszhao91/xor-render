//! 实际Pipeline与持久票据合同：同一次HDR消耗/稳定修订/失败不发布。
use super::*;
use crate::{verify_imported_source_proof, ImportPipeline};
use sha2::{Digest, Sha256};
use std::{fs, sync::Arc};

const HDR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/environment/radiance-values.hdr"
));
const PROFILE: &str = "xor-editor-render-environment/1";
fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(EnvironmentCookImporter::new()));
    pipeline
}

#[test]
fn environment_cook_uses_same_source_proof_and_stable_persisted_revision() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source.HDR");
    fs::write(&path, HDR).unwrap();
    let id = AssetId::from_u64(7401);
    let pipeline = pipeline(root.path());
    let options = ImportOptions::default();
    let first = pipeline
        .cook_as(id, &path, &options, PROFILE, 1 << 20)
        .unwrap();
    let proof = first.source_proof.as_ref().unwrap();
    assert!(proof.external.is_empty());
    assert_eq!(proof.main.project_path, "source.HDR");
    assert_eq!(proof.main.sha256, <[u8; 32]>::from(Sha256::digest(HDR)));
    verify_imported_source_proof(root.path(), &path, proof, 1 << 20).unwrap();
    let decoded =
        super::super::decode_environment_payload(&first.data, Default::default()).unwrap();
    let original = super::super::EnvironmentImporter::load_payload(
        &path,
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    assert_eq!(decoded, original);
    assert_eq!(
        pipeline
            .cook_as(id, &path, &options, PROFILE, 1 << 20)
            .unwrap()
            .version,
        first.version
    );
    assert_eq!(
        pipeline
            .stored_import_options(&id, &path)
            .unwrap()
            .unwrap()
            .metadata["radiance_policy"],
        "PreserveEncodedRadiance"
    );
    assert_eq!(
        pipeline.stored_cook_profile(&id, &path).unwrap().as_deref(),
        Some(PROFILE)
    );
    drop(pipeline);
    let pipeline = self::pipeline(root.path());
    assert_eq!(
        pipeline.restored_version_for_source(&id, &path),
        Some(first.version)
    );
    let again = pipeline
        .cook_as(id, &path, &options, PROFILE, 1 << 20)
        .unwrap();
    assert_eq!(again.data, first.data);
    assert_eq!(again.version, first.version);
    let metadata = root.path().join(".xor/import-metadata.json");
    let original_record = fs::read(&metadata).unwrap();
    let mut bad_options = options.clone();
    bad_options.compression_quality = Some(80);
    assert!(pipeline
        .cook_as(id, &path, &bad_options, PROFILE, 1 << 20)
        .is_err());
    bad_options.compression_quality = None;
    bad_options.metadata.insert("srgb".into(), "true".into());
    assert!(pipeline
        .cook_as(id, &path, &bad_options, PROFILE, 1 << 20)
        .is_err());
    assert_eq!(fs::read(&metadata).unwrap(), original_record);
    fs::write(&path, b"truncated HDR").unwrap();
    assert!(pipeline
        .cook_as(id, &path, &options, PROFILE, 1 << 20)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(first.version));
    assert_eq!(fs::read(&metadata).unwrap(), original_record);
    fs::write(&path, HDR).unwrap();
    fs::remove_file(&metadata).unwrap();
    fs::create_dir(&metadata).unwrap();
    assert!(pipeline
        .cook_as(AssetId::from_u64(7402), &path, &options, PROFILE, 1 << 20)
        .is_err());
    assert_eq!(pipeline.get_version(&AssetId::from_u64(7402)), None);
    assert_eq!(pipeline.get_version(&id), Some(first.version));
}
