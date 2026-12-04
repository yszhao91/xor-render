//! 严格Cook持久票据，与既有元数据/版本域共享唯一拥有者。
use super::*;
impl ImportMetadataStore {
    pub(in crate::import_pipeline) fn options_for_source(
        &self,
        id: &AssetId,
        path: &Path,
    ) -> XorResult<Option<ImportOptions>> {
        Ok(self.record_for_source(id, path)?.map(|r| r.options.clone()))
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::import_pipeline) fn record_cooked(
        &mut self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
        version: AssetVersion,
        modified_unix_seconds: u64,
        dependencies: Vec<AssetId>,
        content_hash: String,
        source_proof: Option<&ImportedSourceProof>,
        profile: &str,
    ) -> XorResult<()> {
        let metadata = std::fs::metadata(path).map_err(|e| XorError::message(e.to_string()))?;
        let modified_unix_nanos = metadata
            .modified()
            .map_err(|e| XorError::message(e.to_string()))?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| XorError::message(e.to_string()))?
            .as_nanos();
        if source_proof.is_some_and(|p| p.main.bytes != metadata.len()) {
            return Err(XorError::message("Cook发布前主源长度已改变，请重试"));
        }
        self.replace_record(ImportMetadataRecord {
            asset_id,
            source_path: source_proof.map_or_else(
                || {
                    path.strip_prefix(&self.root)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/")
                },
                |p| p.main.project_path.clone(),
            ),
            options: options.clone(),
            version: version.get(),
            modified_unix_seconds,
            modified_unix_nanos,
            source_size: metadata.len(),
            dependencies,
            content_hash: Some(content_hash),
            source_proof: source_proof.cloned(),
            cook_profile: source_proof.map(|_| profile.to_owned()),
        })
    }
}
