//! 持久证明冷查询与反向源关系；不建立第二套缓存/版本管理器。
use crate::import_pipeline::{AssetId, AssetVersion, ImportPipeline, ImportedSourceProof};
use std::path::Path;
use xor_base::{XorError, XorResult};

impl ImportPipeline {
    /// 返回同稳定ID和实际主路径的票据证明；此查询不重复内容hash。
    pub fn stored_source_proof(
        &self,
        id: &AssetId,
        path: &Path,
    ) -> XorResult<Option<ImportedSourceProof>> {
        let Some(store) = &self.metadata_store else {
            return Ok(None);
        };
        Ok(store
            .lock()
            .record_for_source(id, path)?
            .and_then(|r| r.source_proof.clone()))
    }

    /// 返回实际成功Cook的配方；None旧票据不会被补成新Model配方。
    pub fn stored_cook_profile(&self, id: &AssetId, path: &Path) -> XorResult<Option<String>> {
        let Some(store) = &self.metadata_store else {
            return Ok(None);
        };
        Ok(store
            .lock()
            .record_for_source(id, path)?
            .and_then(|r| r.cook_profile.clone()))
    }

    /// 冷重验持久proof；缺proof返回false，失效或非法证明返回结构化错误。
    pub fn verify_stored_source_proof(
        &self,
        id: &AssetId,
        path: &Path,
        max_source_bytes: u64,
    ) -> XorResult<bool> {
        let Some(store) = &self.metadata_store else {
            return Ok(false);
        };
        let (root, proof) = {
            let store = store.lock();
            (
                store.root.clone(),
                store
                    .record_for_source(id, path)?
                    .and_then(|r| r.source_proof.clone()),
            )
        };
        let Some(proof) = proof else { return Ok(false) };
        super::verify_imported_source_proof(&root, path, &proof, max_source_bytes)?;
        Ok(true)
    }

    /// 已删除外源也可反查父资产；参数是严格项目相对路径，不要求存在catalog ID。
    pub fn source_parents(&self, project_path: &str) -> XorResult<Vec<AssetId>> {
        super::paths::check_name(project_path)?;
        let Some(store) = &self.metadata_store else {
            return Ok(Vec::new());
        };
        let mut result = store
            .lock()
            .records()
            .iter()
            .filter(|row| {
                row.source_proof.as_ref().is_some_and(|proof| {
                    proof
                        .external
                        .iter()
                        .any(|entry| entry.project_path == project_path)
                })
            })
            .map(|row| row.asset_id)
            .collect::<Vec<_>>();
        result.sort_by_key(|id| id.as_u64());
        result.dedup();
        Ok(result)
    }

    /// 仅在冷refresh扫描实际持久proof；外源改变/删掉返回父IDs，主删由catalog清理。
    /// 结构与额度错误不会吞成普通Stale；不宣称连续文件系统快照。
    pub fn stale_source_dependents(&self, max_source_bytes: u64) -> XorResult<Vec<AssetId>> {
        if max_source_bytes == 0 {
            return Err(XorError::message("来源冷刷新联合限额不能为零"));
        }
        let Some(store) = &self.metadata_store else {
            return Ok(Vec::new());
        };
        let (root, proofs) = {
            let store = store.lock();
            let proofs = store
                .records()
                .iter()
                .filter_map(|r| r.source_proof.as_ref().map(|p| (r.asset_id, p.clone())))
                .collect::<Vec<_>>();
            (store.root.clone(), proofs)
        };
        let mut result = Vec::new();
        for (id, proof) in proofs {
            super::validate_shape(&proof, max_source_bytes)?;
            let main = root.join(&proof.main.project_path);
            match std::fs::symlink_metadata(&main) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(XorError::message(format!("冷刷新主来源不可检查: {e}"))),
                Ok(_) => {}
            }
            if super::verify_imported_source_proof(&root, &main, &proof, max_source_bytes).is_err()
            {
                result.push(id);
            }
        }
        result.sort_by_key(|id| id.as_u64());
        result.dedup();
        Ok(result)
    }

    pub(in crate::import_pipeline) fn restored_proof_version(
        &self,
        id: &AssetId,
        path: &Path,
    ) -> Option<AssetVersion> {
        let store = self.metadata_store.as_ref()?.lock();
        let row = store.record_for_source(id, path).ok()??;
        let required = self
            .find_importer(path)
            .is_some_and(|importer| importer.requires_source_proof());
        match &row.source_proof {
            Some(proof) => {
                super::verify_imported_source_proof(&store.root, path, proof, 1 << 30).ok()?;
                Some(AssetVersion::new(row.version))
            }
            None if required => None,
            None => store.restored_version_for_source(id, path),
        }
    }
}
