//! 两次实际 PNG Cook，跨管线重开验证缓存；无配置不能冒充已缓存。
use std::{path::Path, sync::Arc};
use xor_asset::importers::{cook_dependency_identity, CookDependencyIdentity};
use xor_asset::{AssetId, ImportOptions, ImportPipeline, TextureImporter};

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    pipeline
}

#[test]
fn actual_png_cold_reopen_obeys_build_dependency_identity() {
    let configured = matches!(
        cook_dependency_identity(),
        CookDependencyIdentity::Configured { .. }
    );
    if let Ok(expected) = std::env::var("XOR_TEST_EXPECT_DEPENDENCY_IDENTITY") {
        match expected.as_str() {
            "configured" => assert!(configured),
            "not-configured" => assert!(!configured),
            _ => panic!("未知验收模式：{expected}"),
        }
    }
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source.png");
    image::RgbaImage::from_fn(4, 2, |x, y| {
        image::Rgba([x as u8 * 60, y as u8 * 120, 96, 255])
    })
    .save(&path)
    .unwrap();
    let id = AssetId::from_u64(0x4242);
    let options = ImportOptions::default();
    let first_pipeline = pipeline(root.path());
    let first = first_pipeline
        .cook_or_reuse_as(id, &path, &options, "identity-contract/1", 4096)
        .unwrap();
    assert!(!first.data.is_empty());
    let first_stats = first_pipeline.cook_artifact_cache_stats();
    assert_eq!(first_stats.producer_calls, 1);
    assert_eq!(first_stats.records, u64::from(configured));
    assert!(first_stats.last_error.is_none());
    drop(first_pipeline);

    let reopened = pipeline(root.path());
    let second = reopened
        .cook_or_reuse_as(id, &path, &options, "identity-contract/1", 4096)
        .unwrap();
    assert_eq!(first.data, second.data);
    assert_eq!(first.version, second.version);
    assert_eq!(first.source_proof, second.source_proof);
    let stats = reopened.cook_artifact_cache_stats();
    assert_eq!(stats.producer_calls, u64::from(!configured));
    assert_eq!(stats.hits, u64::from(configured));
    assert_eq!(stats.records, u64::from(configured));
    assert!(stats.last_error.is_none());
}
