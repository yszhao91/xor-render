//! 同一Importer捕获与提交前核验；不把前后重验承诺为连续文件系统快照。
use crate::import_pipeline::{
    fingerprint, AssetImporter, ImportOptions, ImportPipeline, ImportedSourceOutput,
};
use std::path::{Path, PathBuf};
use xor_base::{XorError, XorResult};

impl ImportPipeline {
    pub(in crate::import_pipeline) fn source_project_root(&self, path: &Path) -> PathBuf {
        self.metadata_store.as_ref().map_or_else(
            || {
                path.parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."))
                    .to_path_buf()
            },
            |store| store.lock().root.clone(),
        )
    }
}

pub(in crate::import_pipeline) fn import_verified(
    importer: &dyn AssetImporter,
    path: &Path,
    options: &ImportOptions,
    project_root: &Path,
    limit: u64,
    before: Option<(u64, [u8; 32])>,
) -> XorResult<ImportedSourceOutput> {
    import_verified_retained(importer, path, options, project_root, limit, before, 0)
}
pub(in crate::import_pipeline) fn import_verified_retained(
    importer: &dyn AssetImporter,
    path: &Path,
    options: &ImportOptions,
    project_root: &Path,
    limit: u64,
    before: Option<(u64, [u8; 32])>,
    retained: u64,
) -> XorResult<ImportedSourceOutput> {
    let before = match before {
        None if importer.requires_source_proof() => Some(fingerprint::source_info(path, limit)?),
        value => value,
    };
    let output = importer.import_with_cook_retained(path, options, Some(project_root), retained)?;
    match &output.source_proof {
        Some(proof) => {
            if before.is_some_and(|value| value != (proof.main.bytes, proof.main.sha256)) {
                return Err(XorError::message(
                    "导入捕获主源与Cook开始前字节不一致，请重试",
                ));
            }
            super::verify_imported_source_proof(project_root, path, proof, limit)?;
        }
        None if importer.requires_source_proof() => {
            return Err(XorError::message("实际导入器要求同次源证明，但未返回证明"));
        }
        None if before.is_some() && before != Some(fingerprint::source_info(path, limit)?) => {
            return Err(XorError::message("Cook导入期间主源发生变化，请重试"));
        }
        None => {}
    }
    Ok(output)
}
