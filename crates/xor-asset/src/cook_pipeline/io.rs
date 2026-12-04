//! Cook 管线的文件系统边界。

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// 递归扫描源目录，并稳定排序以保证相同输入得到相同任务顺序。
pub(super) fn scan_source_files(
    source_dir: &Path,
    output_dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut pending = vec![source_dir.to_path_buf()];
    let mut files = Vec::new();

    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory)
            .map_err(|error| format!("读取资源目录 {} 失败：{error}", directory.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("读取目录项 {} 失败：{error}", directory.display()))?;
            let path = entry.path();
            if path.starts_with(output_dir) {
                continue;
            }
            let file_type = entry
                .file_type()
                .map_err(|error| format!("读取资源类型 {} 失败：{error}", path.display()))?;
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() {
                files.push(path);
            }
        }
    }

    files.sort_by(|left, right| {
        left.to_string_lossy()
            .replace('\\', "/")
            .cmp(&right.to_string_lossy().replace('\\', "/"))
    });
    Ok(files)
}

/// 对文件内容计算稳定的 FNV-1a 64 位摘要，供同一 Cook 会话增量判断。
///
/// 发布完整性由 `xor-build` 的 SHA-256 清单负责；这里选择较轻量的摘要避免
/// 资产扫描热路径重复承担密码学哈希成本。
pub(super) fn calculate_checksum(path: &Path) -> Result<u64, String> {
    const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
    const FNV_PRIME: u64 = 1_099_511_628_211;

    let mut file = File::open(path)
        .map_err(|error| format!("打开待 Cook 资源 {} 失败：{error}", path.display()))?;
    let mut checksum = FNV_OFFSET;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("读取待 Cook 资源 {} 失败：{error}", path.display()))?;
        if read == 0 {
            break;
        }
        for byte in &buffer[..read] {
            checksum ^= u64::from(*byte);
            checksum = checksum.wrapping_mul(FNV_PRIME);
        }
    }
    Ok(checksum)
}

/// 当前基线执行确定性的无损 Cook：真实读取并复制资源，而不是伪造产物大小。
///
/// 类型专用压缩和转码将由导入器扩展点接管；在适配器不存在时保留原始字节，
/// 比静默生成虚假“优化资源”更安全。
pub(super) fn copy_asset(source: &Path, output: &Path) -> Result<u64, String> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("创建 Cook 目录 {} 失败：{error}", parent.display()))?;
    }
    std::fs::copy(source, output).map_err(|error| {
        format!(
            "Cook 复制 {} 到 {} 失败：{error}",
            source.display(),
            output.display()
        )
    })
}
