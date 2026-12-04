//! 发行字节只依同一pin清单；不把组件自述manifest当第三方来源证明。
use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn deploy(
    component: &Path,
    destination: &Path,
    pin: &Value,
    architecture: &str,
) -> Result<(), String> {
    let sources = super::dxc_component::verify(component, pin, architecture)?;
    // 在任何发布写入前核完整组件；已有相同字节不改mtime，不重复触发下游构建。
    // 未知已有文件绝不覆盖；升级须另走已证明的受管理迁移，本片只支持同pin幂等。
    let same_component = sources.iter().all(|(name, bytes)| {
        fs::read(destination.join(name)).ok().as_deref() == Some(bytes.as_slice())
    });
    if destination.exists() && !same_component {
        return Err("已有DXC组件不等于当前pin，拒绝覆盖；保留旧组件核实升级来源".into());
    }
    let parent = destination.parent().ok_or("部署目录没有父目录")?;
    let profile = parent.parent().ok_or("部署目录不属于profile/native/dxc")?;
    let validator = sources
        .iter()
        .find(|(name, _)| *name == "dxil.dll")
        .ok_or("缺固定validator")?;
    let validator_targets = [profile.join("dxil.dll"), profile.join("deps/dxil.dll")];
    for target in &validator_targets {
        if target.exists() && fs::read(target).map_err(|e| e.to_string())? != validator.1 {
            return Err(format!(
                "已有validator不等于当前pin，拒绝覆盖：{}",
                target.display()
            ));
        }
    }
    if !same_component {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let temporary = parent.join(format!(".dxc-{}-new", std::process::id()));
        fs::create_dir(&temporary).map_err(|e| e.to_string())?;
        for (name, bytes) in &sources {
            fs::write(temporary.join(name), bytes).map_err(|e| e.to_string())?;
        }
        fs::rename(&temporary, destination).map_err(|e| e.to_string())?;
    }
    for target in validator_targets {
        if target.exists() {
            continue;
        }
        fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| e.to_string())?;
        file.write_all(&validator.1).map_err(|e| e.to_string())?;
    }
    Ok(())
}
