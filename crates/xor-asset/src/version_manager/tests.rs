//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_asset_version_initial() {
    let version = AssetVersion::initial();
    assert_eq!(version.get(), 0);
}

#[test]
fn test_asset_version_increment() {
    let mut version = AssetVersion::initial();
    version.increment();
    assert_eq!(version.get(), 1);
    version.increment();
    assert_eq!(version.get(), 2);
}

#[test]
fn test_asset_version_next() {
    let version = AssetVersion::new(5);
    let next = version.next();
    assert_eq!(next.get(), 6);
    assert_eq!(version.get(), 5); // 原版本不变
}

#[test]
fn test_asset_version_display() {
    let version = AssetVersion::new(42);
    assert_eq!(format!("{}", version), "v42");
}

#[test]
fn test_version_info_creation() {
    let asset_id = AssetId::new();
    let info = AssetVersionInfo::new(asset_id);
    assert_eq!(info.asset_id, asset_id);
    assert_eq!(info.version.get(), 0);
    assert_eq!(info.modified_time, 0);
    assert!(info.content_hash.is_none());
}

#[test]
fn test_version_info_update() {
    let asset_id = AssetId::new();
    let mut info = AssetVersionInfo::new(asset_id);

    info.update(1000, Some("hash1".to_string()));
    assert_eq!(info.version.get(), 1);
    assert_eq!(info.modified_time, 1000);
    assert_eq!(info.content_hash.as_deref(), Some("hash1"));

    info.update(2000, Some("hash2".to_string()));
    assert_eq!(info.version.get(), 2);
    assert_eq!(info.modified_time, 2000);
    assert_eq!(info.content_hash.as_deref(), Some("hash2"));
}

#[test]
fn test_version_info_needs_update() {
    let asset_id = AssetId::new();
    let mut info = AssetVersionInfo::new(asset_id);
    info.update(1000, Some("hash1".to_string()));

    assert!(!info.needs_update(1000)); // 相同时间
    assert!(!info.needs_update(500)); // 更早时间
    assert!(info.needs_update(2000)); // 更新时间
}

#[test]
fn test_version_info_needs_update_by_hash() {
    let asset_id = AssetId::new();
    let mut info = AssetVersionInfo::new(asset_id);
    info.update(1000, Some("hash1".to_string()));

    assert!(!info.needs_update_by_hash("hash1")); // 相同哈希
    assert!(info.needs_update_by_hash("hash2")); // 不同哈希
}

#[test]
fn test_version_manager_register() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    let version = manager.register(asset_id);
    assert_eq!(version.get(), 0);
    assert_eq!(manager.len(), 1);
}

#[test]
fn test_version_manager_get() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    manager.register(asset_id);
    let info = manager.get(&asset_id);
    assert!(info.is_some());
    assert_eq!(info.unwrap().asset_id, asset_id);
}

#[test]
fn test_version_manager_update() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    manager.register(asset_id);
    let version = manager.update(&asset_id, 1000, Some("hash1".to_string()));
    assert!(version.is_some());
    assert_eq!(version.unwrap().get(), 1);

    let info = manager.get(&asset_id).unwrap();
    assert_eq!(info.version.get(), 1);
    assert_eq!(info.modified_time, 1000);
}

#[test]
fn test_version_manager_needs_update() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    manager.register(asset_id);
    manager.update(&asset_id, 1000, Some("hash1".to_string()));

    assert!(!manager.needs_update(&asset_id, 1000));
    assert!(manager.needs_update(&asset_id, 2000));
}

#[test]
fn test_version_manager_needs_update_by_hash() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    manager.register(asset_id);
    manager.update(&asset_id, 1000, Some("hash1".to_string()));

    assert!(!manager.needs_update_by_hash(&asset_id, "hash1"));
    assert!(manager.needs_update_by_hash(&asset_id, "hash2"));
}

#[test]
fn test_version_manager_remove() {
    let mut manager = AssetVersionManager::new();
    let asset_id = AssetId::new();

    manager.register(asset_id);
    assert_eq!(manager.len(), 1);

    let removed = manager.remove(&asset_id);
    assert!(removed.is_some());
    assert_eq!(manager.len(), 0);
}

#[test]
fn test_version_manager_clear() {
    let mut manager = AssetVersionManager::new();
    manager.register(AssetId::new());
    manager.register(AssetId::new());
    assert_eq!(manager.len(), 2);

    manager.clear();
    assert_eq!(manager.len(), 0);
    assert!(manager.is_empty());
}
