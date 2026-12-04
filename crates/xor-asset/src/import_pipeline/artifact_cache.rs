//! 项目本地派生产物；Mutex守护整个读取/发布窗口，不替代作者MetadataStore。
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
mod api;
mod filesystem;
mod index;
mod index_codec;
mod key;
mod manifest;
mod prune;
mod read;
#[cfg(test)]
mod tests;
pub(super) use read::ReadRequest;
mod types;
mod usage;
mod write;
mod write_peak;
pub(super) use key::artifact_key;
pub(super) use types::ArtifactOutput;
use types::{Blob, Entry, Index, Record, RecordWrite, Role};
pub use types::{CookArtifactCacheLimits, CookArtifactCacheStats, CookArtifactReadLimits};
pub(super) use write::WriteRequest;

pub(super) struct CookArtifactCache {
    root: PathBuf,
    lock: Option<filesystem::WriterLock>,
    limits: CookArtifactCacheLimits,
    entries: BTreeMap<String, Entry>,
    clock: u64,
    stats: CookArtifactCacheStats,
}
pub(super) struct CachedArtifact {
    pub output: ArtifactOutput,
    pub missing: bool,
    pub previous: Vec<(crate::TextureMipRecipe, String)>,
}
fn fail(value: impl std::fmt::Display) -> xor_base::XorError {
    xor_base::XorError::message(format!("Cook产物缓存: {value}"))
}
pub(in crate::import_pipeline) fn output_digest(bytes: &[u8]) -> String {
    digest(bytes)
}
impl CookArtifactCache {
    pub(super) fn resident_bytes(&self) -> u64 {
        self.stats.index_resident_bytes
    }
    pub(super) fn enabled(&self) -> bool {
        self.lock.is_some()
            && self.limits.max_disk_bytes > 0
            && self.limits.max_records > 0
            && self.limits.max_index_bytes > 0
    }
    pub(super) fn note_error(&mut self, error: impl std::fmt::Display) {
        self.stats.last_error = Some(error.to_string());
    }
    pub(super) fn note_producer(&mut self) {
        self.stats.producer_calls = self.stats.producer_calls.saturating_add(1);
    }
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash_name(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
