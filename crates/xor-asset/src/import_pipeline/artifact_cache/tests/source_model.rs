use super::*;
struct Unknown(crate::TextureImporter);
impl AssetImporter for Unknown {
    fn extensions(&self) -> &[&str] {
        &["png"]
    }
    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        self.0.import(path, options)
    }
}
#[test]
fn cook_artifacts_model_external_proof_borrowed_wire_and_unknown_producer_are_strict() {
    let root = tempfile::tempdir().unwrap();
    let path = fixture::source(root.path());
    let id = AssetId::from_u64(762);
    let options = ImportOptions::default();
    let pipeline = fixture::pipeline(root.path());
    let first = pipeline
        .cook_or_reuse_as(id, &path, &options, "model/1", 4096)
        .unwrap();
    assert_eq!(first.source_proof.as_ref().unwrap().external.len(), 1);
    crate::validate_encoded_model_payload(&first.data, Default::default()).unwrap();
    let decoded = crate::decode_model_payload(&first.data, Default::default()).unwrap();
    assert_eq!(decoded.meshes.len(), 1);
    let mut corrupt = first.data.clone();
    let last = corrupt.len() - 1;
    corrupt[last] ^= 1;
    assert!(crate::validate_encoded_model_payload(&corrupt, Default::default()).is_err());
    drop(decoded);
    drop(pipeline);
    let mut pipeline = fixture::pipeline(root.path());
    let warm = pipeline
        .cook_or_reuse_as(id, &path, &options, "model/1", 4096)
        .unwrap();
    assert_eq!(warm.data, first.data);
    assert_eq!(warm.source_proof, first.source_proof);
    assert_eq!(warm.version, first.version);
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 0);
    let bin = root.path().join("tri.bin");
    let saved = std::fs::read(&bin).unwrap();
    let mut changed = saved.clone();
    changed[..4].copy_from_slice(&0.125f32.to_le_bytes());
    std::fs::write(&bin, &changed).unwrap();
    let next = pipeline
        .cook_or_reuse_as(id, &path, &options, "model/1", 4096)
        .unwrap();
    assert_ne!(next.data, first.data);
    assert_eq!(next.version.get(), first.version.get() + 1);
    let metadata = std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    std::fs::remove_file(&bin).unwrap();
    assert!(pipeline
        .cook_or_reuse_as(id, &path, &options, "model/1", 4096)
        .is_err());
    assert_eq!(
        std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
    std::fs::write(&bin, changed).unwrap();
    let small = crate::ModelImportLimits {
        max_output_bytes: next.data.len() as u64 - 1,
        ..Default::default()
    };
    pipeline.register_importer(Arc::new(crate::ModelImporter::new().with_limits(small)));
    assert!(pipeline
        .cook_or_reuse_as(id, &path, &options, "model/1", 4096)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(next.version));
    let png = root.path().join("unknown.png");
    fixture::png(&png);
    pipeline.register_importer(Arc::new(Unknown(crate::TextureImporter::new())));
    let old = pipeline.cook_artifact_cache_stats().producer_calls;
    for _ in 0..2 {
        pipeline
            .cook_or_reuse_as(AssetId::from_u64(763), &png, &options, "unknown/1", 4096)
            .unwrap();
    }
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, old + 2);
    // 真内置RGBA身份存在；合法自定义BC7未知身份只关该请求cache，不拒绝接口。
    assert!(crate::TextureImporter::new()
        .cook_artifact_fingerprint(&options)
        .unwrap()
        .is_some());
    let native = ImportOptions {
        metadata: std::collections::HashMap::from([("format".into(), "bc7".into())]),
        ..Default::default()
    };
    assert!(crate::TextureImporter::new()
        .cook_artifact_fingerprint(&native)
        .unwrap()
        .is_none());
}
