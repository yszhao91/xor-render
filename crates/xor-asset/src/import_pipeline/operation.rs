//! 资产管线通用导入与批处理。
use super::*;

impl ImportPipeline {
    /// 导入资源
    ///
    /// # 参数
    /// - `path`: 源文件路径
    /// - `options`: 导入选项
    ///
    /// # 返回
    /// 导入结果
    pub fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<ImportResult> {
        let asset_id = self.get_or_create_asset_id(path);
        self.import_as(asset_id, path, options)
    }

    /// 使用目录索引提供的稳定 ID 导入，避免不同进程产生不同资源身份。
    pub fn import_as(
        &self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
    ) -> XorResult<ImportResult> {
        let start_time = web_time::Instant::now();

        // 查找导入器
        let importer = self
            .find_importer(path)
            .ok_or_else(|| xor_base::XorError::message(format!("No importer for {:?}", path)))?;

        let normalized = importer.normalize_options(options)?;
        let options = normalized.as_ref();

        // 检查是否需要重新导入
        let version_manager = self.version_manager.lock();
        let current_version = version_manager.get_version(&asset_id);
        drop(version_manager);

        if !options.force_reimport {
            if let Some(version) = current_version {
                if !importer.needs_reimport(path, version) {
                    return Err(xor_base::XorError::message("Asset is up to date"));
                }
            }
        }

        // 执行导入
        let project_root = self.source_project_root(path);
        let ImportedSourceOutput {
            data,
            dependencies,
            source_proof,
        } = super::source_proof::import_verified(
            importer.as_ref(),
            path,
            options,
            &project_root,
            1 << 30,
            None,
        )?;

        // 更新版本
        let mut version_manager = self.version_manager.lock();
        let modified_time = std::fs::metadata(path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let version =
            AssetVersion::new(version_manager.get_version(&asset_id).map_or(Ok(1), |v| {
                v.get()
                    .checked_add(1)
                    .ok_or_else(|| xor_base::XorError::message("导入资源修订已耗尽"))
            })?);
        // 普通import保留逐次升版本合同；有proof必须同样先持久成功再发布。
        let profile = "xor-import/source-proof/1";
        let receipt = source_proof.as_ref().map(|proof| {
            super::fingerprint::receipt_with_proof(
                proof.main.sha256,
                profile,
                options,
                &data,
                Some(proof),
            )
        });
        if let Some(store) = &self.metadata_store {
            match &receipt {
                Some(receipt) => store.lock().record_cooked(
                    asset_id,
                    path,
                    options,
                    version,
                    modified_time,
                    dependencies.clone(),
                    receipt.clone(),
                    source_proof.as_ref(),
                    profile,
                )?,
                None => store.lock().record(
                    asset_id,
                    path,
                    options,
                    version,
                    modified_time,
                    dependencies.clone(),
                )?,
            }
        }
        version_manager.restore(asset_id, version, modified_time, receipt);
        drop(version_manager);
        self.path_to_asset
            .lock()
            .insert(path.to_path_buf(), asset_id);
        self.dependency_graph
            .lock()
            .replace_dependencies(asset_id, dependencies.iter().copied());

        let duration_ms = start_time.elapsed().as_millis() as u64;

        Ok(ImportResult {
            asset_id,
            version,
            data,
            dependencies,
            source_proof,
            duration_ms,
        })
    }

    /// 批量导入资源
    pub fn import_batch(
        &self,
        paths: &[PathBuf],
        options: &ImportOptions,
    ) -> Vec<XorResult<ImportResult>> {
        paths
            .iter()
            .map(|path| self.import(path, options))
            .collect()
    }
}
