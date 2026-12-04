//! 原模块的测试/示例所有权保持；单独编译源承载原用例。
use super::*;

#[test]
fn test_package_version() {
    let version = PackageVersion::new(1, 2);
    assert_eq!(version.major(), 1);
    assert_eq!(version.minor(), 2);
}

#[test]
fn test_asset_entry_creation() {
    let entry = AssetEntry::new(
        PathBuf::from("test.txt"),
        0,
        100,
        200,
        CompressionMethod::Deflate,
        12345,
    );
    assert_eq!(entry.compressed_size(), 100);
    assert_eq!(entry.uncompressed_size(), 200);
    assert_eq!(entry.compression_ratio(), 0.5);
}

#[test]
fn test_package_manifest() {
    let mut manifest = PackageManifest::new(PackageVersion::new(1, 0));
    let entry = AssetEntry::new(
        PathBuf::from("test.txt"),
        0,
        100,
        200,
        CompressionMethod::None,
        0,
    );
    manifest.add_entry(entry);
    assert_eq!(manifest.entry_count(), 1);
    assert_eq!(manifest.total_size(), 100);
}

#[test]
fn test_package_builder() {
    let mut builder = PackageBuilder::new(PackageVersion::new(1, 0), CompressionMethod::None);
    let data = b"Hello, World!";
    builder.add_asset(PathBuf::from("test.txt"), data);
    let manifest = builder.build();
    assert_eq!(manifest.entry_count(), 1);
}

#[test]
fn test_asset_packer_creation() {
    let packer = AssetPacker::new(PackageVersion::new(1, 0));
    assert_eq!(packer.version().major(), 1);
    assert_eq!(packer.default_compression(), CompressionMethod::Deflate);
}

#[test]
fn test_asset_packer_with_compression() {
    let packer =
        AssetPacker::new(PackageVersion::new(1, 0)).with_compression(CompressionMethod::Lz4);
    assert_eq!(packer.default_compression(), CompressionMethod::Lz4);
}

#[test]
fn test_pack_multiple_assets() {
    let packer = AssetPacker::new(PackageVersion::new(1, 0));
    let assets = vec![
        (PathBuf::from("file1.txt"), b"data1".to_vec()),
        (PathBuf::from("file2.txt"), b"data2".to_vec()),
    ];
    let manifest = packer.pack_assets(assets);
    assert_eq!(manifest.entry_count(), 2);
}

#[test]
fn test_manifest_get_entry() {
    let mut manifest = PackageManifest::new(PackageVersion::new(1, 0));
    let path = PathBuf::from("test.txt");
    let entry = AssetEntry::new(path.clone(), 0, 100, 200, CompressionMethod::None, 0);
    manifest.add_entry(entry);
    assert!(manifest.get_entry(&path).is_some());
    assert!(manifest
        .get_entry(&PathBuf::from("nonexistent.txt"))
        .is_none());
}

#[test]
fn test_manifest_compression_stats() {
    let mut manifest = PackageManifest::new(PackageVersion::new(1, 0));
    manifest.add_entry(AssetEntry::new(
        PathBuf::from("file1.txt"),
        0,
        50,
        100,
        CompressionMethod::Deflate,
        0,
    ));
    manifest.add_entry(AssetEntry::new(
        PathBuf::from("file2.txt"),
        50,
        75,
        150,
        CompressionMethod::Deflate,
        0,
    ));
    assert_eq!(manifest.total_uncompressed_size(), 250);
    assert_eq!(manifest.average_compression_ratio(), 0.5);
}

#[test]
fn test_builder_offset_tracking() {
    let mut builder = PackageBuilder::new(PackageVersion::new(1, 0), CompressionMethod::None);
    builder.add_asset(PathBuf::from("file1.txt"), b"data1");
    let offset1 = builder.current_offset();
    builder.add_asset(PathBuf::from("file2.txt"), b"data2");
    let offset2 = builder.current_offset();
    assert!(offset2 > offset1);
}
