//! 单文件票据有界读写与替换；不宣称整个Cook或跨进程发布事务原子。
use super::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
const MAX_METADATA_BYTES: u64 = 64 * 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(super) fn read(path: &Path) -> XorResult<Vec<u8>> {
    let file = std::fs::File::open(path)
        .map_err(|e| XorError::message(format!("读取导入元数据失败: {e}")))?;
    let mut bytes = Vec::new();
    file.take(MAX_METADATA_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| XorError::message(format!("读取导入元数据失败: {e}")))?;
    if bytes.len() as u64 > MAX_METADATA_BYTES {
        return Err(XorError::message("导入元数据超过64MiB限额"));
    }
    Ok(bytes)
}
impl ImportMetadataStore {
    pub(in crate::import_pipeline) fn persist(&self) -> XorResult<()> {
        let bytes = serde_json::to_vec_pretty(&MetadataDocument {
            schema_version: SCHEMA_VERSION,
            records: self.records.clone(),
        })
        .map_err(|e| XorError::message(format!("序列化导入元数据失败: {e}")))?;
        if bytes.len() as u64 > MAX_METADATA_BYTES {
            return Err(XorError::message("导入元数据超过64MiB限额"));
        }
        let parent = self
            .path
            .parent()
            .ok_or_else(|| XorError::message("导入元数据路径缺少父目录"))?;
        std::fs::create_dir_all(parent)
            .map_err(|e| XorError::message(format!("创建导入元数据目录失败: {e}")))?;
        let temp = parent.join(format!(
            ".import-metadata.{}-{}.tmp",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| XorError::message(format!("创建导入元数据临时文件失败: {e}")))?;
        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        // 原生必须先关闭句柄再替换；wasm标准库没有可析构的文件句柄。
        #[cfg(not(target_arch = "wasm32"))]
        drop(file);
        let result = written.and_then(|()| std::fs::rename(&temp, &self.path));
        if let Err(error) = result {
            let _ = std::fs::remove_file(&temp);
            return Err(XorError::message(format!("替换导入元数据失败: {error}")));
        }
        Ok(())
    }
}
