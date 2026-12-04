//! 原有导入管线合同。
use super::*;
use std::fs;
use tempfile::TempDir;

struct TestImporter;

impl AssetImporter for TestImporter {
    fn extensions(&self) -> &[&str] {
        &["txt"]
    }

    fn import(&self, path: &Path, _options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let data = fs::read(path).map_err(|e| xor_base::XorError::message(e.to_string()))?;
        Ok((data, vec![]))
    }
}

#[test]
fn test_import_pipeline_creation() {
    let pipeline = ImportPipeline::new();
    assert_eq!(pipeline.importers.len(), 0);
}

#[test]
fn test_register_importer() {
    let mut pipeline = ImportPipeline::new();

    let importer = Arc::new(TestImporter);
    pipeline.register_importer(importer);

    assert_eq!(pipeline.importers.len(), 1);
    assert!(pipeline.importers.contains_key("txt"));
}

#[test]
fn test_import_asset() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.txt");
    fs::write(&test_file, "test content").unwrap();

    let mut pipeline = ImportPipeline::new();

    let importer = Arc::new(TestImporter);
    pipeline.register_importer(importer);

    let options = ImportOptions::default();
    let result = pipeline.import(&test_file, &options);

    assert!(result.is_ok());
    let import_result = result.unwrap();
    assert_eq!(import_result.data, b"test content");
    assert_eq!(import_result.dependencies.len(), 0);
}

#[test]
fn test_import_batch() {
    let temp_dir = TempDir::new().unwrap();
    let file1 = temp_dir.path().join("test1.txt");
    let file2 = temp_dir.path().join("test2.txt");

    fs::write(&file1, "content1").unwrap();
    fs::write(&file2, "content2").unwrap();

    let mut pipeline = ImportPipeline::new();

    let importer = Arc::new(TestImporter);
    pipeline.register_importer(importer);

    let options = ImportOptions::default();
    let results = pipeline.import_batch(&[file1, file2], &options);

    assert_eq!(results.len(), 2);
    assert!(results[0].is_ok());
    assert!(results[1].is_ok());
}

#[test]
fn test_get_dependencies() {
    let pipeline = ImportPipeline::new();

    let asset_id = AssetId::new();
    let deps = pipeline.get_dependencies(&asset_id);
    assert_eq!(deps.len(), 0);
}

#[test]
fn test_clear_cache() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.txt");
    fs::write(&test_file, "test content").unwrap();

    let mut pipeline = ImportPipeline::new();

    let importer = Arc::new(TestImporter);
    pipeline.register_importer(importer);

    let options = ImportOptions::default();
    let _ = pipeline.import(&test_file, &options);

    pipeline.clear_cache().unwrap();

    let version_manager = pipeline.version_manager.lock();
    assert!(version_manager.is_empty());
}

#[test]
fn import_as_preserves_catalog_id_and_accepts_uppercase_extension() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("TEST.TXT");
    fs::write(&test_file, "content").unwrap();
    let mut pipeline = ImportPipeline::new();
    pipeline.register_importer(Arc::new(TestImporter));
    let expected = AssetId::from_u64(42);

    let result = pipeline
        .import_as(expected, &test_file, &ImportOptions::default())
        .unwrap();

    assert_eq!(result.asset_id, expected);
}

#[test]
fn persistent_metadata_restores_unchanged_asset_version() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("stable.txt");
    fs::write(&path, "stable").unwrap();
    let asset_id = AssetId::from_virtual_path("stable.txt");
    let mut first = ImportPipeline::new()
        .with_metadata_root(temp.path())
        .unwrap();
    first.register_importer(Arc::new(TestImporter));
    let imported = first
        .import_as(asset_id, &path, &ImportOptions::default())
        .unwrap();
    drop(first);

    let second = ImportPipeline::new()
        .with_metadata_root(temp.path())
        .unwrap();

    assert_eq!(
        second.restored_version_for_source(&asset_id, &path),
        Some(imported.version)
    );
    assert!(temp.path().join(".xor/import-metadata.json").is_file());
}
