use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Compression method
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionMethod {
    None,
    Deflate,
    Lz4,
    Zstd,
}

/// Package format version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackageVersion {
    major: u16,
    minor: u16,
}

impl PackageVersion {
    pub fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub fn major(&self) -> u16 {
        self.major
    }

    pub fn minor(&self) -> u16 {
        self.minor
    }
}

/// Asset entry in package
#[derive(Debug, Clone)]
pub struct AssetEntry {
    path: PathBuf,
    offset: u64,
    compressed_size: u64,
    uncompressed_size: u64,
    compression: CompressionMethod,
    checksum: u32,
}

impl AssetEntry {
    pub fn new(
        path: PathBuf,
        offset: u64,
        compressed_size: u64,
        uncompressed_size: u64,
        compression: CompressionMethod,
        checksum: u32,
    ) -> Self {
        Self {
            path,
            offset,
            compressed_size,
            uncompressed_size,
            compression,
            checksum,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn compressed_size(&self) -> u64 {
        self.compressed_size
    }

    pub fn uncompressed_size(&self) -> u64 {
        self.uncompressed_size
    }

    pub fn compression(&self) -> CompressionMethod {
        self.compression
    }

    pub fn checksum(&self) -> u32 {
        self.checksum
    }

    pub fn compression_ratio(&self) -> f32 {
        if self.uncompressed_size == 0 {
            0.0
        } else {
            self.compressed_size as f32 / self.uncompressed_size as f32
        }
    }
}

/// Package manifest
#[derive(Debug, Clone)]
pub struct PackageManifest {
    version: PackageVersion,
    entries: HashMap<PathBuf, AssetEntry>,
    total_size: u64,
}

impl PackageManifest {
    pub fn new(version: PackageVersion) -> Self {
        Self {
            version,
            entries: HashMap::new(),
            total_size: 0,
        }
    }

    pub fn add_entry(&mut self, entry: AssetEntry) {
        self.total_size += entry.compressed_size();
        self.entries.insert(entry.path().to_path_buf(), entry);
    }

    pub fn get_entry(&self, path: &Path) -> Option<&AssetEntry> {
        self.entries.get(path)
    }

    pub fn entries(&self) -> &HashMap<PathBuf, AssetEntry> {
        &self.entries
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn total_size(&self) -> u64 {
        self.total_size
    }

    pub fn version(&self) -> PackageVersion {
        self.version
    }

    pub fn total_uncompressed_size(&self) -> u64 {
        self.entries.values().map(|e| e.uncompressed_size()).sum()
    }

    pub fn average_compression_ratio(&self) -> f32 {
        if self.entries.is_empty() {
            0.0
        } else {
            let total_compressed: u64 = self.entries.values().map(|e| e.compressed_size()).sum();
            let total_uncompressed: u64 =
                self.entries.values().map(|e| e.uncompressed_size()).sum();
            if total_uncompressed == 0 {
                0.0
            } else {
                total_compressed as f32 / total_uncompressed as f32
            }
        }
    }
}

/// Package builder
pub struct PackageBuilder {
    manifest: PackageManifest,
    compression: CompressionMethod,
    current_offset: u64,
}

impl PackageBuilder {
    pub fn new(version: PackageVersion, compression: CompressionMethod) -> Self {
        Self {
            manifest: PackageManifest::new(version),
            compression,
            current_offset: 0,
        }
    }

    pub fn add_asset(&mut self, path: PathBuf, data: &[u8]) -> u32 {
        let uncompressed_size = data.len() as u64;
        let compressed_size = self.compress(data).len() as u64;
        let checksum = self.calculate_checksum(data);

        let entry = AssetEntry::new(
            path,
            self.current_offset,
            compressed_size,
            uncompressed_size,
            self.compression,
            checksum,
        );

        self.current_offset += compressed_size;
        self.manifest.add_entry(entry);
        checksum
    }

    pub fn build(self) -> PackageManifest {
        self.manifest
    }

    pub fn compression(&self) -> CompressionMethod {
        self.compression
    }

    pub fn current_offset(&self) -> u64 {
        self.current_offset
    }

    fn compress(&self, data: &[u8]) -> Vec<u8> {
        match self.compression {
            CompressionMethod::None => data.to_vec(),
            CompressionMethod::Deflate | CompressionMethod::Lz4 | CompressionMethod::Zstd => {
                // Simplified: just return original data
                // Real implementation would use actual compression
                data.to_vec()
            }
        }
    }

    fn calculate_checksum(&self, data: &[u8]) -> u32 {
        // Simple checksum (CRC32 would be better)
        data.iter().fold(0u32, |acc, &b| acc.wrapping_add(b as u32))
    }
}

/// Asset packer
pub struct AssetPacker {
    default_compression: CompressionMethod,
    version: PackageVersion,
}

impl AssetPacker {
    pub fn new(version: PackageVersion) -> Self {
        Self {
            default_compression: CompressionMethod::Deflate,
            version,
        }
    }

    pub fn with_compression(mut self, compression: CompressionMethod) -> Self {
        self.default_compression = compression;
        self
    }

    pub fn create_builder(&self) -> PackageBuilder {
        PackageBuilder::new(self.version, self.default_compression)
    }

    pub fn pack_assets(&self, assets: Vec<(PathBuf, Vec<u8>)>) -> PackageManifest {
        let mut builder = self.create_builder();
        for (path, data) in assets {
            builder.add_asset(path, &data);
        }
        builder.build()
    }

    pub fn version(&self) -> PackageVersion {
        self.version
    }

    pub fn default_compression(&self) -> CompressionMethod {
        self.default_compression
    }
}

impl Default for AssetPacker {
    fn default() -> Self {
        Self::new(PackageVersion::new(1, 0))
    }
}

#[cfg(test)]
mod tests;
