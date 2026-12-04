//! 旧元数据迁移合同。
use super::*;

#[test]
fn legacy_metadata_migrates_and_rewrites_current_schema() {
    let directory = tempfile::tempdir().expect("temporary project");
    let metadata_path = directory.path().join(".xor").join("import-metadata.json");
    std::fs::create_dir_all(metadata_path.parent().unwrap()).unwrap();
    std::fs::write(
            &metadata_path,
            r#"{"records":[{"asset_id":7,"source_path":"assets/a.png","version":3,"modified_unix_seconds":9}]}"#,
        )
        .unwrap();

    let store = ImportMetadataStore::open(directory.path()).expect("migrate metadata");
    let rewritten: serde_json::Value =
        serde_json::from_slice(&std::fs::read(metadata_path).unwrap()).unwrap();

    assert_eq!(store.records()[0].version, 3);
    assert_eq!(rewritten["schema_version"], SCHEMA_VERSION);
}
