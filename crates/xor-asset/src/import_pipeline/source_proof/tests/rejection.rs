//! 项目域、目录/联合额度与导入阶段竞态均在发布前拒绝。
use super::fixture::*;
use crate::import_pipeline::*;
use std::{fs, sync::Arc};

#[test]
fn source_proof_paths_joint_budget_and_capture_races_reject_before_publication() {
    let f = Fixture::new();
    let pipeline = f.pipeline(Behavior::Stable);
    let first = f.cook(&pipeline).unwrap();
    let proof = first.source_proof.unwrap();
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &proof, 12).is_ok());
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &proof, 11).is_err());
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &proof, 0).is_err());
    for malicious in [
        "",
        "/shared.bin",
        "../shared.bin",
        "models/../shared.bin",
        "./shared.bin",
        "x//y",
        "C:/outside",
        "x\\y",
    ] {
        let mut bad = proof.clone();
        bad.external[0].project_path = malicious.to_owned();
        assert!(
            verify_imported_source_proof(f.root.path(), &f.main, &bad, 4096).is_err(),
            "{malicious}"
        );
    }
    let mut bad = proof.clone();
    bad.external.push(proof.main.clone());
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &bad, 4096).is_err());
    let mut bad = proof.clone();
    bad.external[0].bytes = u64::MAX;
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &bad, u64::MAX).is_err());
    let mut bad = proof.clone();
    bad.external = vec![proof.external[0].clone(); 65_536];
    assert!(verify_imported_source_proof(f.root.path(), &f.main, &bad, u64::MAX).is_err());
    let outside = tempfile::tempdir().unwrap();
    let path = outside.path().join("outside.bin");
    fs::write(&path, b"x").unwrap();
    assert!(ImportedSourceDependency::from_bytes(f.root.path(), &path, b"x").is_err());

    for behavior in [
        Behavior::MainBeforeCapture,
        Behavior::MainAfterCapture,
        Behavior::ExternalAfterCapture,
        Behavior::NoProof,
    ] {
        let fresh = Fixture::new();
        let mut pipeline = fresh.pipeline(Behavior::Stable);
        let accepted = fresh.cook(&pipeline).unwrap();
        let original = fs::read(fresh.metadata()).unwrap();
        pipeline.register_importer(Arc::new(SourceImporter(behavior)));
        assert!(fresh.cook(&pipeline).is_err());
        assert_eq!(pipeline.get_version(&fresh.id), Some(accepted.version));
        assert_eq!(fs::read(fresh.metadata()).unwrap(), original);
        assert_eq!(pipeline.get_dependencies(&fresh.id), accepted.dependencies);
    }
    // 普通import_as也不能绕开requires_source_proof或在失败前发布版本。
    let fresh = Fixture::new();
    let pipeline = fresh.pipeline(Behavior::NoProof);
    assert!(pipeline
        .import_as(fresh.id, &fresh.main, &ImportOptions::default())
        .is_err());
    assert_eq!(pipeline.get_version(&fresh.id), None);
    assert!(!fresh.metadata().exists());
}
