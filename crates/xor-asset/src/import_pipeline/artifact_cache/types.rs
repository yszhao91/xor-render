//! 可再生成的项目本地产物限额；不改变作者票据或原CPU额度。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookArtifactCacheLimits {
    pub max_disk_bytes: u64,
    pub max_records: u32,
    pub max_index_bytes: u64,
}
impl Default for CookArtifactCacheLimits {
    fn default() -> Self {
        Self {
            max_disk_bytes: 4 << 30,
            max_records: 100_000,
            max_index_bytes: 64 << 20,
        }
    }
}
/// 仅逻辑产物与实际执行计数；不代表RSS、VRAM或FPS。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CookArtifactCacheStats {
    pub hits: u64,
    pub misses: u64,
    pub producer_calls: u64,
    pub writes: u64,
    pub evictions: u64,
    pub records: u64,
    pub disk_bytes: u64,
    /// 最近冷检查时真实文件大小；外部修改在下一冷open/commit/GC才刷新。
    pub disk_observed_bytes: u64,
    pub index_resident_bytes: u64,
    pub last_error: Option<String>,
    pub enabled: bool,
}
/// 大wire读取前的保守联合费用：全部wire×decode_multiplier+固定工作+retained。
/// 倍数同时涵盖返回wire、typed解码和Vec→Arc临时副本，不是逐role限额。
#[derive(Debug, Clone, Copy, Default)]
pub struct CookArtifactReadLimits {
    pub max_wire_bytes: u64,
    pub max_joint_bytes: u64,
    pub retained_source_bytes: u64,
    pub decode_multiplier: u32,
    pub fixed_working_bytes: u64,
}
impl CookArtifactReadLimits {
    pub(super) fn admits(self, wire: u64, manifest: u64) -> bool {
        wire <= self.max_wire_bytes
            && self.decode_multiplier >= 2
            && wire
                .checked_mul(self.decode_multiplier.into())
                .and_then(|n| n.checked_add(manifest.checked_mul(16)?))
                .and_then(|n| n.checked_add(self.fixed_working_bytes))
                .and_then(|n| n.checked_add(self.retained_source_bytes))
                .is_some_and(|n| n <= self.max_joint_bytes.min(1 << 30))
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Blob {
    pub digest: String,
    pub bytes: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    pub key: String,
    pub manifest: Blob,
    #[serde(deserialize_with = "super::index_codec::blobs")]
    pub blobs: Vec<Blob>,
    pub touched: u64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Index {
    pub version: u32,
    #[serde(deserialize_with = "super::index_codec::entries")]
    pub entries: Vec<Entry>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub version: u32,
    pub key: String,
    pub receipt: String,
    pub role_output: bool,
    pub proof: crate::ImportedSourceProof,
    pub output_proof: Option<crate::ImportedSourceProof>,
    pub dependencies: Vec<crate::AssetId>,
    pub primary: Blob,
    pub roles: Vec<Role>,
}
#[derive(Serialize)]
pub(super) struct RecordWrite<'a> {
    pub version: u32,
    pub key: &'a str,
    pub receipt: &'a str,
    pub role_output: bool,
    pub proof: &'a crate::ImportedSourceProof,
    pub output_proof: Option<&'a crate::ImportedSourceProof>,
    pub dependencies: &'a [crate::AssetId],
    pub primary: Blob,
    pub roles: Vec<Role>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Role {
    pub recipe: String,
    pub blob: Blob,
}
pub(in crate::import_pipeline) struct ArtifactOutput {
    pub primary: crate::ImportedSourceOutput,
    pub roles: Vec<crate::ImportedTextureRole>,
}
