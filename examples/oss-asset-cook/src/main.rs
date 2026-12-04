//! 外部应用自己的 Cargo.lock 驱动真实 PNG Cook 与跨管线缓存复用。
use std::{path::Path, sync::Arc};
use xor_asset::importers::{CookDependencyIdentity, cook_dependency_identity};
use xor_asset::{AssetId, ImportOptions, ImportPipeline, TextureImporter};

fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(TextureImporter::new()));
    pipeline
}

fn main() {
    let CookDependencyIdentity::Configured { lock_sha256 } = cook_dependency_identity() else {
        panic!("请先将 XOR_ASSET_DEPENDENCY_LOCK 绑定本示例自己的 Cargo.lock");
    };
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("example.png");
    image::RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([x as u8 * 60, y as u8 * 60, 128, 255])
    })
    .save(&path)
    .unwrap();
    let id = AssetId::from_u64(1001);
    let options = ImportOptions::default();
    let first_pipeline = pipeline(root.path());
    let first = first_pipeline
        .cook_or_reuse_as(id, &path, &options, "external-example/1", 4096)
        .unwrap();
    assert!(!first.data.is_empty());
    assert_eq!(first_pipeline.cook_artifact_cache_stats().producer_calls, 1);
    drop(first_pipeline);

    let reopened = pipeline(root.path());
    let second = reopened
        .cook_or_reuse_as(id, &path, &options, "external-example/1", 4096)
        .unwrap();
    assert_eq!(first.data, second.data);
    assert_eq!(first.version, second.version);
    assert_eq!(first.source_proof, second.source_proof);
    let stats = reopened.cook_artifact_cache_stats();
    assert_eq!((stats.producer_calls, stats.hits), (0, 1));
    assert!(stats.last_error.is_none());
    println!("实际 PNG 两次 Cook 通过：首次执行 1，重开命中 1；依赖摘要 {lock_sha256:02x?}");
}
