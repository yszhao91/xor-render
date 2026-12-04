//! 原路径链接/项目域与实际文件有界捕获。
use super::*;
pub(super) fn checked_path(root: &Path, path: &Path) -> XorResult<PathBuf> {
    // 复用唯一proof路径检查，包含Windows junction；这里只借空字节，不读取来源。
    ImportedSourceDependency::from_bytes(root, path, &[])?;
    let canonical = path.canonicalize().map_err(io_error)?;
    if !canonical.starts_with(root) {
        return Err(XorError::message("模型外部来源越过项目root"));
    }
    // 沿原绝对路径逐组件检查，不能因\\?前缀或link/..的canonical结果提前结束。
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(io_error)?.join(path)
    };
    let mut cursor = PathBuf::new();
    for component in absolute.components() {
        if component == std::path::Component::CurDir {
            continue;
        }
        if component == std::path::Component::ParentDir {
            cursor.pop();
            continue;
        }
        cursor.push(component.as_os_str());
        if matches!(
            component,
            std::path::Component::Prefix(_) | std::path::Component::RootDir
        ) {
            continue;
        }
        let metadata = std::fs::symlink_metadata(&cursor).map_err(io_error)?;
        let linked = metadata.file_type().is_symlink();
        #[cfg(windows)]
        let linked = {
            use std::os::windows::fs::MetadataExt;
            linked || metadata.file_attributes() & 0x400 != 0
        };
        if linked {
            return Err(XorError::message("模型来源不接受symlink/junction/reparse"));
        }
    }
    Ok(canonical)
}
pub(super) fn read(path: &Path, max: u64) -> XorResult<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(io_error)?;
    let size = file.metadata().map_err(io_error)?.len();
    if size > max {
        return Err(budget_error());
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(size).map_err(io_error)?)
        .map_err(io_error)?;
    bytes.resize(usize::try_from(size).map_err(io_error)?, 0);
    let mut file = file;
    file.read_exact(&mut bytes).map_err(io_error)?;
    let mut extra = [0u8; 1];
    if file.read(&mut extra).map_err(io_error)? != 0 {
        return Err(XorError::message("模型来源捕获期间尺寸变化"));
    }
    Ok(bytes)
}
