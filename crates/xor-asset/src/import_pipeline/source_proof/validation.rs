//! 先有界目录检查，后重新读取全部实际源；没有连续FS snapshot承诺。
use super::paths;
use crate::import_pipeline::{fingerprint, ImportedSourceProof};
use std::collections::HashSet;
use std::path::Path;
use xor_base::{XorError, XorResult};

const MAX_ENTRIES: usize = 65_536;
const MAX_DIRECTORY_BYTES: usize = 16 * 1024 * 1024;
pub(super) const MAX_PROOF_SOURCE_BYTES: u64 = 1 << 30;

pub(crate) fn validate_shape(proof: &ImportedSourceProof, limit: u64) -> XorResult<()> {
    if limit == 0 || proof.external.len() >= MAX_ENTRIES {
        return Err(XorError::message("来源证明条目数或联合源限额无效"));
    }
    let mut names = HashSet::new();
    let (mut bytes, mut directory) = (0_u64, 0_usize);
    for entry in std::iter::once(&proof.main).chain(&proof.external) {
        paths::check_name(&entry.project_path)?;
        if !names.insert(entry.project_path.as_str()) {
            return Err(XorError::message("来源证明含重复主/外文件路径"));
        }
        bytes = bytes
            .checked_add(entry.bytes)
            .filter(|&n| n <= limit.min(MAX_PROOF_SOURCE_BYTES))
            .ok_or_else(|| XorError::message("来源证明联合源字节超过限额"))?;
        directory = directory
            .checked_add(entry.project_path.len())
            .filter(|&n| n <= MAX_DIRECTORY_BYTES)
            .ok_or_else(|| XorError::message("来源证明路径目录超过16MiB限额"))?;
    }
    Ok(())
}

pub(in crate::import_pipeline) fn verify_entries(
    project_root: &Path,
    proof: &ImportedSourceProof,
    limit: u64,
) -> XorResult<()> {
    validate_shape(proof, limit)?;
    let root = paths::root(project_root)?;
    let mut actual_paths = HashSet::new();
    let mut remaining = limit.min(MAX_PROOF_SOURCE_BYTES);
    for entry in std::iter::once(&proof.main).chain(&proof.external) {
        let path = paths::resolve(&root, &entry.project_path)?;
        let actual = path
            .canonicalize()
            .map_err(|e| XorError::message(e.to_string()))?;
        if !actual_paths.insert(actual) {
            return Err(XorError::message("来源证明含同一实际文件的重复身份"));
        }
        let (bytes, digest) = fingerprint::source_info(&path, remaining)?;
        if (bytes, digest) != (entry.bytes, entry.sha256) {
            return Err(XorError::message(format!(
                "来源证明失效: {}",
                entry.project_path
            )));
        }
        remaining = remaining
            .checked_sub(bytes)
            .ok_or_else(|| XorError::message("来源联合字节溢出"))?;
    }
    Ok(())
}

/// 用同项目根冷重验主文件与实际外部来源；主身份必须对应path，所有源计联合额度。
/// 主机绝对路径不来自proof；同capture与前后hash不保证验证结束后的连续稳定快照。
pub fn verify_imported_source_proof(
    project_root: &Path,
    path: &Path,
    proof: &ImportedSourceProof,
    max_source_bytes: u64,
) -> XorResult<()> {
    validate_shape(proof, max_source_bytes)?;
    if paths::project_path(project_root, path)? != proof.main.project_path {
        return Err(XorError::message("来源证明主文件与实际导入路径不一致"));
    }
    verify_entries(project_root, proof, max_source_bytes)
}
