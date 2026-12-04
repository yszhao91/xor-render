use super::{ModelLodDirectoryError as Error, ModelLodDirectoryLimits, ModelLodManifest};
use std::{fs::File, io::Read, path::Path};

/// 后台冷读取；先验证文件上限并有界读取，文件增长也不能越过限制。
pub fn load_model_lod_manifest(
    path: &Path,
    limits: ModelLodDirectoryLimits,
) -> Result<ModelLodManifest, Error> {
    let file = File::open(path).map_err(|error| Error::Io(error.to_string()))?;
    if file
        .metadata()
        .map_err(|error| Error::Io(error.to_string()))?
        .len()
        > limits.max_bytes
    {
        return Err(Error::Capacity);
    }
    let bounded = limits.max_bytes.checked_add(1).ok_or(Error::Capacity)?;
    let mut bytes = Vec::new();
    file.take(bounded)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::Io(error.to_string()))?;
    if bytes.len() as u64 > limits.max_bytes {
        return Err(Error::Capacity);
    }
    let manifest: ModelLodManifest =
        serde_json::from_slice(&bytes).map_err(|error| Error::Json(error.to_string()))?;
    manifest.validate(limits)?;
    Ok(manifest)
}
