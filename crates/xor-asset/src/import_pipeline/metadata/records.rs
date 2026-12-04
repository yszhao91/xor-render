//! 向后兼容票据结构；无proof不写新字段，不改变其他Importer旧JSON。
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::import_pipeline) struct ImportMetadataRecord {
    pub(in crate::import_pipeline) asset_id: AssetId,
    pub(in crate::import_pipeline) source_path: String,
    pub(in crate::import_pipeline) options: ImportOptions,
    pub(in crate::import_pipeline) version: u64,
    pub(in crate::import_pipeline) modified_unix_seconds: u64,
    pub(in crate::import_pipeline) modified_unix_nanos: u128,
    pub(in crate::import_pipeline) source_size: u64,
    pub(in crate::import_pipeline) content_hash: Option<String>,
    pub(in crate::import_pipeline) dependencies: Vec<AssetId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::import_pipeline) source_proof: Option<ImportedSourceProof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(in crate::import_pipeline) cook_profile: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct MetadataDocument {
    pub(super) schema_version: u32,
    pub(super) records: Vec<ImportMetadataRecord>,
}

#[derive(Debug, Deserialize)]
struct LegacyDocumentV0 {
    records: Vec<LegacyRecordV0>,
}
#[derive(Debug, Deserialize)]
struct LegacyRecordV0 {
    asset_id: AssetId,
    source_path: String,
    version: u64,
    modified_unix_seconds: u64,
}

pub(super) fn migrate_v0(value: serde_json::Value) -> XorResult<Vec<ImportMetadataRecord>> {
    let legacy: LegacyDocumentV0 = serde_json::from_value(value)
        .map_err(|e| XorError::message(format!("迁移 v0 导入元数据失败: {e}")))?;
    Ok(legacy
        .records
        .into_iter()
        .map(|row| ImportMetadataRecord {
            asset_id: row.asset_id,
            source_path: row.source_path,
            options: ImportOptions::default(),
            version: row.version,
            modified_unix_seconds: row.modified_unix_seconds,
            modified_unix_nanos: 0,
            source_size: 0,
            content_hash: None,
            dependencies: Vec::new(),
            source_proof: None,
            cook_profile: None,
        })
        .collect())
}

pub(super) fn source_metadata(path: &Path) -> (u128, u64) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return (0, 0);
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    (modified, metadata.len())
}
