//! 固定官方DXC组件校验，原Cargo构建和显式Runtime打包共同使用。
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

pub(super) fn verify<'a>(
    component: &Path,
    pin: &'a Value,
    architecture: &str,
) -> Result<Vec<(&'a str, Vec<u8>)>, String> {
    let directory = fs::symlink_metadata(component).map_err(|e| e.to_string())?;
    if !directory.is_dir() || is_link(&directory) {
        return Err("DXC组件须为实际目录".into());
    }
    let files = pin["architectures"][architecture]["files"]
        .as_array()
        .ok_or("缺架构文件清单")?;
    let manifest_bytes = read_regular(&component.join("component.json"), 64 << 10)?;
    let manifest: Value = serde_json::from_slice(&manifest_bytes).map_err(|e| e.to_string())?;
    if manifest["archive_sha512"] != pin["archive"]["sha512"]
        || manifest["architecture"] != architecture
        || manifest["files"] != pin["architectures"][architecture]["files"]
        || manifest["release"] != pin["release"]
        || manifest["deployment"] != pin["deployment"]
    {
        return Err("组件不是固定官方archive/目标架构".into());
    }
    let mut sources = Vec::new();
    for item in files {
        let name = item["name"].as_str().ok_or("缺文件名")?;
        if Path::new(name).components().count() != 1 {
            return Err("固定组件名必须为单文件名".into());
        }
        let source = component.join(name);
        let expected = item["bytes"].as_u64().ok_or("缺固定大小")?;
        let bytes = read_regular(&source, expected)?;
        if bytes.len() as u64 != expected
            || format!("{:x}", Sha256::digest(&bytes)) != item["sha256"].as_str().ok_or("缺SHA")?
        {
            return Err(format!("固定DXC组件文件身份不符：{name}"));
        }
        sources.push((name, bytes));
    }
    sources.push(("component.json", manifest_bytes));
    Ok(sources)
}

pub(super) fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let fail = |error: std::io::Error| format!("读取DXC组件 {} 失败：{error}", path.display());
    let metadata = fs::symlink_metadata(path).map_err(fail)?;
    if !metadata.is_file() || is_link(&metadata) || metadata.len() > limit {
        return Err(format!("DXC组件不是有界普通文件：{}", path.display()));
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .map_err(fail)?
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(fail)?;
    if data.len() as u64 > limit {
        return Err(format!("读取期间DXC组件超过大小限制：{}", path.display()));
    }
    Ok(data)
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}
