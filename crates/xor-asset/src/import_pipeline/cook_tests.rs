//! 主源/实际Importer.data/配方配对修订与失败不发布合同。
use super::*;
use std::fs;
struct BytesImporter {
    mutate: bool,
}
impl AssetImporter for BytesImporter {
    fn extensions(&self) -> &[&str] {
        &["txt"]
    }
    fn import(&self, path: &Path, _: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let data = fs::read(path).map_err(|e| xor_base::XorError::message(e.to_string()))?;
        if self.mutate {
            fs::write(path, b"changed during import").unwrap();
        }
        Ok((data, Vec::new()))
    }
}
#[test]
fn cook_pairs_actual_payload_preserves_revision_and_rejects_changed_source_before_publish() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("a.txt");
    fs::write(&path, b"original").unwrap();
    let id = AssetId::from_u64(17);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(BytesImporter { mutate: false }));
    let options = ImportOptions::default();
    let legacy = pipeline.import_as(id, &path, &options).unwrap();
    let first = pipeline
        .cook_as(id, &path, &options, "actual-test/1", 4096)
        .unwrap();
    assert_eq!(first.version.get(), legacy.version.get() + 1);
    assert_eq!(first.data, b"original");
    let again = pipeline
        .cook_as(id, &path, &options, "actual-test/1", 4096)
        .unwrap();
    assert_eq!(again.version, first.version);
    drop(pipeline);
    let mut pipeline = ImportPipeline::new()
        .with_metadata_root(root.path())
        .unwrap();
    pipeline.register_importer(Arc::new(BytesImporter { mutate: false }));
    assert_eq!(
        pipeline
            .cook_as(id, &path, &options, "actual-test/1", 4096)
            .unwrap()
            .version,
        first.version
    );
    let new_profile = pipeline
        .cook_as(id, &path, &options, "actual-test/2", 4096)
        .unwrap();
    assert_eq!(new_profile.version.get(), first.version.get() + 1);
    assert!(pipeline
        .cook_as(id, &path, &options, "actual-test/2", 1)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(new_profile.version));
    let next_id = AssetId::from_u64(18);
    pipeline.register_importer(Arc::new(BytesImporter { mutate: true }));
    assert!(pipeline
        .cook_as(next_id, &path, &options, "actual-test/2", 4096)
        .is_err());
    assert_eq!(pipeline.get_version(&next_id), None);
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(root.path().join(".xor/import-metadata.json")).unwrap())
            .unwrap();
    assert_eq!(value["records"].as_array().unwrap().len(), 1);
    assert!(value["records"][0]["content_hash"]
        .as_str()
        .unwrap()
        .starts_with("cook-v1:"));
}
