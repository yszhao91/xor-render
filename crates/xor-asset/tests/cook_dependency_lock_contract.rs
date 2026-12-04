//! 构建准入与生产 build.rs 共用正文，检查真实锁原字节而非人为版本常量。
#[path = "../build_support/dependency_lock.rs"]
mod dependency_lock;

use sha2::{Digest, Sha256};

fn valid() -> String {
    format!(
        "version = 4\n[[package]]\nname = \"xor-asset\"\nversion = \"{}\"\n",
        env!("CARGO_PKG_VERSION")
    )
}

#[test]
fn binds_raw_lock_bytes_without_embedding_host_path() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Cargo.lock");
    let original = valid();
    std::fs::write(&path, &original).unwrap();
    let first = dependency_lock::read(&path, env!("CARGO_PKG_VERSION")).unwrap();
    assert_eq!(first, <[u8; 32]>::from(Sha256::digest(original.as_bytes())));
    std::fs::write(&path, format!("{original}# dependency resolver changed\n")).unwrap();
    assert_ne!(
        first,
        dependency_lock::read(&path, env!("CARGO_PKG_VERSION")).unwrap()
    );
    let generated = dependency_lock::declaration(Some(first));
    assert!(generated.contains("Some(["));
    assert!(!generated.contains(path.to_str().unwrap()));
    assert!(dependency_lock::declaration(None).contains("= None;"));
}

#[test]
fn configured_unreadable_or_invalid_lock_is_rejected() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("Cargo.lock");
    assert!(dependency_lock::read(&path, env!("CARGO_PKG_VERSION")).is_err());
    assert!(dependency_lock::read(
        std::path::Path::new("Cargo.lock"),
        env!("CARGO_PKG_VERSION")
    )
    .is_err());
    for invalid in [
        b"\xff".to_vec(),
        b"[broken".to_vec(),
        b"version = 4".to_vec(),
        b"version = 4\n[[package]]\nname = 'xor-asset'\nversion = '0.0.0'".to_vec(),
        valid().replace("version = 4", "version = 999").into_bytes(),
        valid().replace("xor-asset", "other-package").into_bytes(),
        format!("{}\n[[package]]\nname = 'invalid'\n", valid()).into_bytes(),
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert!(dependency_lock::read(&path, env!("CARGO_PKG_VERSION")).is_err());
    }
}
