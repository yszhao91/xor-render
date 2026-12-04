//! 旧Cook和同源用途Cook共用唯一原子票据发布尾。
use super::*;
use std::collections::HashSet;
use xor_base::XorError;
pub(super) struct CookPublication<'a> {
    pub asset_id: AssetId,
    pub path: &'a Path,
    pub options: &'a ImportOptions,
    pub profile: &'a str,
    pub source_hash: [u8; 32],
    pub output: ImportedSourceOutput,
    pub started: web_time::Instant,
}
impl ImportPipeline {
    pub(super) fn publish_cook(&self, publication: CookPublication<'_>) -> XorResult<ImportResult> {
        let CookPublication {
            asset_id,
            path,
            options,
            profile,
            source_hash,
            output,
            started,
        } = publication;
        let ImportedSourceOutput {
            data,
            dependencies,
            source_proof,
        } = output;
        let receipt = super::fingerprint::receipt_with_proof(
            source_hash,
            profile,
            options,
            &data,
            source_proof.as_ref(),
        );
        let modified = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map_err(|e| XorError::message(format!("Cook主源时间不可读: {e}")))?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| XorError::message(e.to_string()))?
            .as_secs();
        let mut versions = self.version_manager.lock();
        let mut metadata = self.metadata_store.as_ref().map(|store| store.lock());
        // 源与产物相同的材质也可能随资产移动解析到不同的稳定直接依赖。
        // 持久票据保存原向量；项目外Cook沿原依赖图比较关系集合。
        let same_dependencies = || {
            if let Some(store) = metadata.as_ref() {
                return store
                    .record_by_id(&asset_id)
                    .is_some_and(|row| row.dependencies == dependencies);
            }
            let graph = self.dependency_graph.lock();
            graph.get_dependencies(&asset_id).map_or_else(
                || dependencies.is_empty(),
                |prior| dependencies.iter().copied().collect::<HashSet<_>>() == *prior,
            )
        };
        let version = match versions.get(&asset_id) {
            Some(info) if info.version.get() == 0 && info.content_hash.is_some() => {
                return Err(XorError::message("Cook持久成功修订不能为零"));
            }
            Some(info)
                if info.content_hash.as_deref() == Some(receipt.as_str())
                    && same_dependencies() =>
            {
                info.version
            }
            Some(info) => AssetVersion::new(
                info.version
                    .get()
                    .checked_add(1)
                    .ok_or_else(|| XorError::message("Cook资源修订已耗尽"))?,
            ),
            None => AssetVersion::new(1),
        };
        // 持久票据写成功后才发布原版本域；失败不能制造本进程成功修订。
        if let Some(store) = metadata.as_mut() {
            store.record_cooked(
                asset_id,
                path,
                options,
                version,
                modified,
                dependencies.clone(),
                receipt.clone(),
                source_proof.as_ref(),
                profile,
            )?;
        }
        drop(metadata);
        versions.restore(asset_id, version, modified, Some(receipt));
        self.dependency_graph
            .lock()
            .replace_dependencies(asset_id, dependencies.iter().copied());
        drop(versions);
        self.path_to_asset
            .lock()
            .insert(path.to_path_buf(), asset_id);
        Ok(ImportResult {
            asset_id,
            version,
            data,
            dependencies,
            source_proof,
            duration_ms: started.elapsed().as_millis() as u64,
        })
    }
}
