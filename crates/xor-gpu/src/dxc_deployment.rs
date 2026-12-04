//! 读取显式Runtime旁已部署的官方组件，验证后交原产品发布stage。
#[path = "../build_support/dxc_component.rs"]
mod dxc_component;
use std::path::Path;

/// 返回本机 x64 Runtime 的已核发行组件及根 validator 字节。
pub fn read_deployed_dxc(directory: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let pin: serde_json::Value =
        serde_json::from_str(include_str!("../tools/dxc-pin.json"))
            .map_err(|error| error.to_string())?;
    let native = directory.join("native");
    let metadata = std::fs::symlink_metadata(&native)
        .map_err(|error| format!("读取已部署DXC目录失败：{error}"))?;
    use std::os::windows::fs::MetadataExt;
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err("已部署DXC的native必须是普通目录".into());
    }
    let sources = dxc_component::verify(&native.join("dxc"), &pin, "x86_64")?;
    let validator = sources
        .iter()
        .find(|(name, _)| *name == "dxil.dll")
        .ok_or("固定DXC缺validator")?;
    let adjacent =
        dxc_component::read_regular(&directory.join("dxil.dll"), validator.1.len() as u64)?;
    if adjacent != validator.1 {
        return Err("Runtime旁dxil.dll与固定DXC validator不同".into());
    }
    let mut result = sources
        .into_iter()
        .map(|(name, bytes)| (format!("native/dxc/{name}"), bytes))
        .collect::<Vec<_>>();
    result.push(("dxil.dll".into(), adjacent));
    Ok(result)
}
