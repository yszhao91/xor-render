//! 只对导入器同次实际捕获字节作摘要，不在这里第二次读取内容。
use super::paths;
use crate::import_pipeline::ImportedSourceDependency;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use xor_base::{XorError, XorResult};

impl ImportedSourceDependency {
    /// 从真实已捕获字节建立身份；调用者仍须先有界读取并由该bytes解码。
    /// 路径检查与bytes摘要不是连续文件系统快照，Cook会再次冷核对实际源。
    pub fn from_bytes(project_root: &Path, path: &Path, bytes: &[u8]) -> XorResult<Self> {
        Ok(Self {
            project_path: Self::actual_project_path(project_root, path)?,
            bytes: bytes.len() as u64,
            sha256: Sha256::digest(bytes).into(),
        })
    }

    /// 复用证明的真实文件路径检查供作者身份比较；不生成内容证明。
    pub(crate) fn actual_project_path(root: &Path, path: &Path) -> XorResult<String> {
        paths::project_path(root, path)
    }

    pub(crate) fn validate_project_path(path: &str) -> XorResult<()> {
        paths::check_name(path)
    }

    /// 有界源文本与同次证明；材质和程序共用一份读取、UTF-8与文件尺寸变化规则。
    pub(crate) fn capture_utf8(root: &Path, path: &Path, max: u64) -> XorResult<(String, Self)> {
        let before = paths::project_path(root, path)?;
        let io_error =
            |e: std::io::Error| XorError::message(format!("读取材质源{}失败：{e}", path.display()));
        let mut file = std::fs::File::open(path).map_err(io_error)?;
        let size = file.metadata().map_err(io_error)?.len();
        if size > max {
            return Err(XorError::message(format!(
                "材质/程序源超过联合读取额度: {}",
                path.display()
            )));
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(size as usize)
            .map_err(|_| XorError::message("材质源捕获分配失败"))?;
        bytes.resize(size as usize, 0);
        file.read_exact(&mut bytes).map_err(io_error)?;
        if file.read(&mut [0u8; 1]).map_err(io_error)? != 0 {
            return Err(XorError::message("材质源在捕获期间尺寸改变"));
        }
        let proof = Self::from_bytes(root, path, &bytes)?;
        if proof.project_path != before {
            return Err(XorError::message("材质源在捕获期间路径改变"));
        }
        let source = String::from_utf8(bytes)
            .map_err(|e| XorError::message(format!("材质源不是UTF-8: {e}")))?;
        Ok((source, proof))
    }
}
