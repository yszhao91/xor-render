//! 轻量身份与版本查找；SourceProof的内容重验只在Pipeline冷入口执行。
use super::*;
impl ImportMetadataStore {
    pub(in crate::import_pipeline) fn record_by_id(
        &self,
        id: &AssetId,
    ) -> Option<&ImportMetadataRecord> {
        let index = self
            .records
            .binary_search_by_key(&id.as_u64(), |r| r.asset_id.as_u64())
            .ok()?;
        self.records.get(index)
    }

    pub(in crate::import_pipeline) fn record_for_source(
        &self,
        id: &AssetId,
        path: &Path,
    ) -> XorResult<Option<&ImportMetadataRecord>> {
        let Some(row) = self.record_by_id(id) else {
            return Ok(None);
        };
        let stored = self
            .resolve_source_path(&row.source_path)
            .canonicalize()
            .map_err(|e| XorError::message(format!("持久导入来源不可定位: {e}")))?;
        let actual = path
            .canonicalize()
            .map_err(|e| XorError::message(e.to_string()))?;
        if stored != actual {
            return Err(XorError::message("稳定资产ID与持久导入来源不一致"));
        }
        Ok(Some(row))
    }

    pub(in crate::import_pipeline) fn restored_version_for_source(
        &self,
        asset_id: &AssetId,
        source_path: &Path,
    ) -> Option<AssetVersion> {
        let row = self.record_for_source(asset_id, source_path).ok()??;
        let (modified, size) = records::source_metadata(source_path);
        (modified == row.modified_unix_nanos && size == row.source_size)
            .then(|| AssetVersion::new(row.version))
    }
}
