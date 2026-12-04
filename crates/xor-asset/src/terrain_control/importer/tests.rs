//! 实际规范文件捕获，不借payload摘要伪造文件证明或把其他Data冒充控制图。
use super::*;
use crate::{encode_terrain_control_payload, TerrainControlPayload};
use sha2::{Digest, Sha256};
#[test]
fn control_importer_reads_real_file_proof_and_rejects_foreign_data_and_settings() {
    let root = tempfile::tempdir().unwrap();
    let source = TerrainControlPayload::automatic(3, 5, Default::default()).unwrap();
    let bytes = encode_terrain_control_payload(&source, Default::default()).unwrap();
    let path = root.path().join("source.terraincontrol");
    std::fs::write(&path, &bytes).unwrap();
    let importer = TerrainControlCookImporter::new();
    let output = importer
        .import_with_source_proof(&path, &Default::default(), Some(root.path()))
        .unwrap();
    assert_eq!(output.data, bytes);
    assert!(output.dependencies.is_empty());
    let proof = output.source_proof.unwrap();
    let expected: [u8; 32] = Sha256::digest(&bytes).into();
    assert_eq!(proof.main.sha256, expected);
    assert_ne!(proof.main.sha256, source.source_digest());
    assert!(proof.external.is_empty());
    let mut options = ImportOptions::default();
    options.metadata.insert("srgb".into(), "true".into());
    assert!(importer
        .import_with_source_proof(&path, &options, Some(root.path()))
        .is_err());
    let other = root.path().join("source.json");
    std::fs::write(&other, &bytes).unwrap();
    assert!(importer
        .import_with_source_proof(&other, &Default::default(), Some(root.path()))
        .is_err());
    assert!(importer
        .validate_cook_artifact(&bytes, &[AssetId::from_u64(1)])
        .is_err());
    let mut corrupted = bytes;
    corrupted[16] ^= 1;
    std::fs::write(&path, &corrupted).unwrap();
    assert!(importer
        .import_with_source_proof(&path, &Default::default(), Some(root.path()))
        .is_err());
}
#[test]
fn control_local_and_worker_joint_caps_are_independent_and_both_enforced() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source.terraincontrol");
    let source = TerrainControlPayload::automatic(3, 5, Default::default()).unwrap();
    std::fs::write(
        &path,
        encode_terrain_control_payload(&source, Default::default()).unwrap(),
    )
    .unwrap();
    assert!(
        TerrainControlCookImporter::new()
            .with_joint_retained(700 << 20)
            .import_with_source_proof(&path, &Default::default(), Some(root.path()))
            .is_ok(),
        "其他载荷不误占256MiB局部控制域"
    );
    assert!(TerrainControlCookImporter::new()
        .with_joint_retained(1 << 30)
        .import_with_source_proof(&path, &Default::default(), Some(root.path()))
        .is_err());
    assert!(TerrainControlCookImporter::new()
        .with_limits(TerrainControlLimits {
            max_cpu_peak_bytes: 0,
            ..Default::default()
        })
        .import_with_source_proof(&path, &Default::default(), Some(root.path()))
        .is_err());
    assert!(
        TerrainControlCookImporter::new()
            .import_with_cook_retained(&path, &Default::default(), Some(root.path()), 1 << 30)
            .is_err(),
        "缓存实际retained也不能漏记"
    );
}
