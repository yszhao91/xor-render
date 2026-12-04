//! 旧通用导入记录与删除；持久替换失败时原目录仍由本Store拥有。
use super::*;
impl ImportMetadataStore {
    pub(in crate::import_pipeline) fn record(
        &mut self,
        asset_id: AssetId,
        source_path: &Path,
        options: &ImportOptions,
        version: AssetVersion,
        modified_unix_seconds: u64,
        dependencies: Vec<AssetId>,
    ) -> XorResult<()> {
        let (modified_unix_nanos, source_size) = records::source_metadata(source_path);
        self.replace_record(ImportMetadataRecord {
            asset_id,
            source_path: source_path
                .strip_prefix(&self.root)
                .unwrap_or(source_path)
                .to_string_lossy()
                .replace('\\', "/"),
            options: options.clone(),
            version: version.get(),
            modified_unix_seconds,
            modified_unix_nanos,
            source_size,
            content_hash: None,
            dependencies,
            source_proof: None,
            cook_profile: None,
        })
    }

    pub(super) fn replace_record(&mut self, row: ImportMetadataRecord) -> XorResult<()> {
        let previous = self.records.clone();
        if let Some(old) = self.records.iter_mut().find(|r| r.asset_id == row.asset_id) {
            *old = row;
        } else {
            self.records.push(row)
        }
        self.records.sort_by_key(|r| r.asset_id.as_u64());
        if let Err(error) = self.persist() {
            self.records = previous;
            return Err(error);
        }
        Ok(())
    }

    pub(in crate::import_pipeline) fn remove(&mut self, asset_id: &AssetId) -> XorResult<()> {
        let previous = self.records.clone();
        self.records.retain(|r| &r.asset_id != asset_id);
        if let Err(error) = self.persist() {
            self.records = previous;
            return Err(error);
        }
        Ok(())
    }

    pub(in crate::import_pipeline) fn clear(&mut self) -> XorResult<()> {
        let previous = std::mem::take(&mut self.records);
        if let Err(error) = self.persist() {
            self.records = previous;
            return Err(error);
        }
        Ok(())
    }
}
