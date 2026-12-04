use std::fs;

use tempfile::tempdir;

use super::*;

#[test]
fn scanner_indexes_known_assets_in_stable_path_order() {
    let directory = tempdir().expect("temporary project");
    fs::create_dir_all(directory.path().join("assets/models")).expect("model directory");
    fs::create_dir_all(directory.path().join("assets/prefabs")).expect("prefab directory");
    fs::create_dir_all(directory.path().join("assets/textures")).expect("texture directory");
    fs::write(directory.path().join("assets/textures/hero.png"), [1, 2, 3]).expect("texture file");
    fs::write(directory.path().join("assets/models/hero.glb"), [4, 5]).expect("model file");
    fs::write(
        directory.path().join("assets/prefabs/player.prefab"),
        [6, 7, 8],
    )
    .expect("prefab file");
    fs::write(directory.path().join("README.md"), "ignored").expect("unknown file");
    fs::write(directory.path().join("assets/textures/studio.hdr"), [9, 10]).expect("HDR source");

    let snapshot = AssetCatalogScanner::new()
        .scan(directory.path())
        .expect("asset catalog");

    assert!(snapshot.issues.is_empty());
    assert_eq!(snapshot.assets.len(), 4);
    assert_eq!(
        snapshot
            .assets
            .iter()
            .find(|asset| asset.name == "studio.hdr")
            .expect("HDR present")
            .kind,
        AssetKind::Data
    );
    let prefab = snapshot
        .assets
        .iter()
        .find(|asset| asset.virtual_path == "assets/prefabs/player.prefab")
        .expect("prefab present");
    assert_eq!(prefab.kind, AssetKind::Prefab);
    assert_eq!(snapshot.assets[0].virtual_path, "assets/models/hero.glb");
    assert_eq!(snapshot.assets[0].kind, AssetKind::Model);
    assert_eq!(snapshot.assets[1].byte_len, 3);
}

#[test]
fn scanner_ignores_default_and_host_specific_directories() {
    let directory = tempdir().expect("temporary project");
    fs::create_dir_all(directory.path().join("target/debug")).expect("target directory");
    fs::create_dir_all(directory.path().join("engine")).expect("engine directory");
    fs::write(
        directory.path().join("target/debug/generated.rs"),
        "ignored",
    )
    .expect("generated file");
    fs::write(directory.path().join("engine/internal.rs"), "ignored").expect("engine file");
    fs::write(directory.path().join("game.rs"), "indexed").expect("script file");

    let snapshot = AssetCatalogScanner::new()
        .ignoring_directory("engine")
        .scan(directory.path())
        .expect("asset catalog");

    assert_eq!(snapshot.assets.len(), 1);
    assert_eq!(snapshot.assets[0].virtual_path, "game.rs");
}

#[test]
fn scanner_rejects_missing_root() {
    let directory = tempdir().expect("temporary project");
    let missing = directory.path().join("missing");
    assert!(AssetCatalogScanner::new().scan(missing).is_err());
}

#[test]
fn snapshot_diff_reports_created_modified_and_removed_assets() {
    let directory = tempdir().expect("temporary asset root");
    fs::write(directory.path().join("old.rs"), "old").expect("old asset");
    fs::write(directory.path().join("changed.rs"), "one").expect("changed asset");
    let scanner = AssetCatalogScanner::new();
    let previous = scanner.scan(directory.path()).expect("previous snapshot");

    fs::remove_file(directory.path().join("old.rs")).expect("remove old asset");
    fs::write(directory.path().join("changed.rs"), "a longer value").expect("modify asset");
    fs::write(directory.path().join("new.rs"), "new").expect("new asset");
    let current = scanner.scan(directory.path()).expect("current snapshot");

    let delta = previous.diff(&current);
    assert_eq!(delta.created[0].name, "new.rs");
    assert_eq!(delta.modified[0].name, "changed.rs");
    assert_eq!(delta.removed[0].name, "old.rs");
    assert!(!delta.is_empty());
}
