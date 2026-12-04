//! 只重写项目内相对 URI；不改外源字节，不让目标目录改变引用对象。
use super::*;
use std::path::Component;

pub(super) fn destination(value: &str) -> XorResult<Vec<String>> {
    let path = uri::relative(value)?;
    let parts = normalized(&[], &path)?;
    if parts.is_empty() || path.extension().and_then(|s| s.to_str()) != Some("gltf") {
        return Err(XorError::message("原型目标必须是项目内 .gltf 文件"));
    }
    Ok(parts)
}

pub(super) fn rewrite(
    json: &mut serde_json::Value,
    source_path: &str,
    destination: &str,
) -> XorResult<()> {
    let mut source = normalized(&[], &uri::relative(source_path)?)?;
    source.pop();
    let mut target = self::destination(destination)?;
    target.pop();
    for table in ["buffers", "images"] {
        for row in json[table].as_array_mut().into_iter().flatten() {
            let Some(value) = row.get("uri").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if value.starts_with("data:") {
                continue;
            }
            let resolved = normalized(&source, &uri::relative(value)?)?;
            let common = target
                .iter()
                .zip(&resolved)
                .take_while(|(a, b)| a == b)
                .count();
            let mut relative = vec!["..".to_string(); target.len() - common];
            relative.extend_from_slice(&resolved[common..]);
            row["uri"] = serde_json::Value::String(encode(&relative.join("/")));
        }
    }
    Ok(())
}

fn normalized(base: &[String], path: &Path) -> XorResult<Vec<String>> {
    let mut parts = base.to_vec();
    for component in path.components() {
        match component {
            Component::Normal(value) => {
                let value = value
                    .to_str()
                    .ok_or_else(|| XorError::message("URI 路径不是 UTF-8"))?;
                parts.push(value.to_string());
            }
            Component::CurDir => {}
            Component::ParentDir if !parts.is_empty() => {
                parts.pop();
            }
            _ => return Err(XorError::message("原型 URI 或目标越过项目根目录")),
        }
    }
    if parts.is_empty() {
        return Err(XorError::message("原型 URI 不能指向项目根目录"));
    }
    Ok(parts)
}

fn encode(value: &str) -> String {
    let mut result = String::new();
    const HEX: &[u8] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            result.push(char::from(byte));
        } else {
            result.push('%');
            result.push(char::from(HEX[usize::from(byte >> 4)]));
            result.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
    result
}
