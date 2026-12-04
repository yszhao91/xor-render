//! 原文件限额在大Vec分配前核验；持久证明只保存项目相对路径。
use super::*;
use crate::ImportedSourceDependency;
use std::io::Read;
pub(super) fn read(
    path: &Path,
    root: &Path,
    request: &TextureRoleImportRequest,
    limits: TextureMipBuildLimits,
) -> XorResult<(Vec<u8>, ImportedSourceDependency)> {
    super::super::images::reject_environment(path)?;
    // 空借用先执行唯一项目路径/符号链接校验，随后打开同一规范项目域路径。
    let checked = ImportedSourceDependency::from_bytes(root, path, &[])?;
    let actual = root.join(&checked.project_path);
    let mut file = std::fs::File::open(&actual).map_err(plan::error)?;
    let len = file.metadata().map_err(plan::error)?.len();
    if len > request.max_source_bytes
        || len
            .checked_add(request.retained_source_bytes)
            .is_none_or(|n| n > limits.max_working_bytes)
    {
        return Err(XorError::message("纹理捕获主源及已驻留owner超过联合额度"));
    }
    let len = usize::try_from(len).map_err(plan::error)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len).map_err(plan::error)?;
    bytes.resize(len, 0);
    file.read_exact(&mut bytes).map_err(plan::error)?;
    let mut extra = [0];
    if file.read(&mut extra).map_err(plan::error)? != 0 {
        return Err(XorError::message("纹理捕获期间主文件增长，请重试"));
    }
    let proof = ImportedSourceDependency::from_bytes(root, &actual, &bytes)?;
    Ok((bytes, proof))
}
