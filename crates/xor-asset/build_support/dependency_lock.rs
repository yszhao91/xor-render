//! 本次构建锁的标准 TOML 准入与原字节摘要；来源真实性由构建宿主负责。
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn read(path: &Path, asset_version: &str) -> Result<[u8; 32], &'static str> {
    if !path.is_absolute() {
        return Err("必须提供实际消费者 Cargo.lock 的绝对路径，或使用 Cargo relative=true 配置");
    }
    let content = std::fs::read(path).map_err(|_| "无法读取指定锁文件")?;
    let text = std::str::from_utf8(&content).map_err(|_| "锁文件不是 UTF-8")?;
    let document: toml::Value = toml::from_str(text).map_err(|_| "锁文件不是合法 TOML")?;
    if !document
        .get("version")
        .and_then(toml::Value::as_integer)
        .is_some_and(|value| (1..=4).contains(&value))
    {
        return Err("不支持或缺失 Cargo.lock version");
    }
    let packages = document
        .get("package")
        .and_then(toml::Value::as_array)
        .ok_or("锁文件缺少 package 数组")?;
    if !packages.iter().all(|package| {
        package.get("name").and_then(toml::Value::as_str).is_some()
            && package
                .get("version")
                .and_then(toml::Value::as_str)
                .is_some()
    }) {
        return Err("锁文件的 package 缺少名称或版本");
    }
    if !packages.iter().any(|package| {
        package.get("name").and_then(toml::Value::as_str) == Some("xor-asset")
            && package.get("version").and_then(toml::Value::as_str) == Some(asset_version)
    }) {
        return Err("锁文件不包含当前版本的 xor-asset，不能作为此次依赖身份");
    }
    Ok(Sha256::digest(content).into())
}

pub fn declaration(digest: Option<[u8; 32]>) -> String {
    format!("pub(super) const DEPENDENCY_LOCK_SHA256: Option<[u8; 32]> = {digest:?};\n")
}
