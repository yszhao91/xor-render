//! 可移植项目路径与实际文件域；拒绝symlink/junction，不把路径规范化当快照。
use std::path::{Path, PathBuf};
use xor_base::{XorError, XorResult};

pub(super) const MAX_PATH_BYTES: usize = 4096;

pub(super) fn root(path: &Path) -> XorResult<PathBuf> {
    let root = path
        .canonicalize()
        .map_err(|e| XorError::message(format!("来源项目根不可定位: {e}")))?;
    if !root.is_dir() {
        return Err(XorError::message("来源项目根不是目录"));
    }
    Ok(root)
}

pub(super) fn check_name(value: &str) -> XorResult<()> {
    if value.is_empty()
        || value.len() > MAX_PATH_BYTES
        || value.contains(['\\', ':', '\0'])
        || value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(XorError::message("来源证明必须使用规范项目相对UTF-8路径"));
    }
    Ok(())
}

pub(super) fn project_path(project_root: &Path, source: &Path) -> XorResult<String> {
    let project_root = root(project_root)?;
    let absolute = if source.is_absolute() {
        source.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| XorError::message(e.to_string()))?
            .join(source)
    };
    let canonical = absolute
        .canonicalize()
        .map_err(|e| XorError::message(format!("来源文件不可定位 {}: {e}", source.display())))?;
    let relative = canonical
        .strip_prefix(&project_root)
        .map_err(|_| XorError::message("来源文件越过项目根"))?;
    // 检查完整原路径祖先；不能在link/..恰好解析为root时提前停止。
    for ancestor in absolute.ancestors() {
        let metadata = std::fs::symlink_metadata(ancestor)
            .map_err(|e| XorError::message(format!("来源路径不可检查: {e}")))?;
        if is_link(&metadata) {
            return Err(XorError::message("来源路径不允许符号链接或目录链接"));
        }
    }
    if !std::fs::metadata(&canonical)
        .map_err(|e| XorError::message(e.to_string()))?
        .is_file()
    {
        return Err(XorError::message("来源证明只允许实际普通文件"));
    }
    let value = relative
        .to_str()
        .ok_or_else(|| XorError::message("来源路径不是UTF-8"))?
        .replace('\\', "/");
    check_name(&value)?;
    Ok(value)
}

pub(super) fn resolve(project_root: &Path, value: &str) -> XorResult<PathBuf> {
    check_name(value)?;
    let source = project_root.join(value);
    if project_path(project_root, &source)? != value {
        return Err(XorError::message("来源证明路径不是实际规范项目身份"));
    }
    Ok(source)
}

fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Windows junction等reparse point同样拒绝，不只检查符号链接类型。
        metadata.file_type().is_symlink() || metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}
