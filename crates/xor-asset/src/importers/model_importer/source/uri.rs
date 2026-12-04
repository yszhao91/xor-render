//! 严格URI解码；网络/绝对路径不进入项目来源证明。
use super::*;
pub(super) fn relative(value: &str) -> XorResult<PathBuf> {
    if value.contains([':', '?', '#', '\\']) {
        return Err(XorError::message("模型外部URI必须为项目内相对路径"));
    }
    let bytes = percent(value.as_bytes())?;
    let value = std::str::from_utf8(&bytes).map_err(io_error)?;
    if value.contains(['\0', ':', '\\']) {
        return Err(XorError::message("模型URI解码后路径非法"));
    }
    let path = PathBuf::from(value);
    if path.is_absolute() || value.starts_with('/') {
        return Err(XorError::message("模型不能依赖绝对主机路径"));
    }
    Ok(path)
}
pub(super) fn data(value: &str, max: u64) -> XorResult<(Vec<u8>, String)> {
    let (header, value) = value
        .strip_prefix("data:")
        .and_then(|s| s.split_once(','))
        .ok_or_else(|| XorError::message("模型data URI无效"))?;
    let mime = header
        .strip_suffix(";base64")
        .ok_or_else(|| XorError::message("模型data URI只接受显式base64"))?;
    if !matches!(
        mime,
        "image/png" | "image/jpeg" | "application/octet-stream" | "application/gltf-buffer"
    ) {
        return Err(XorError::message("模型data URI MIME无效"));
    }
    if !value.len().is_multiple_of(4) {
        return Err(XorError::message("模型base64长度无效"));
    }
    let capacity = value.len() / 4 * 3;
    let padding = value
        .as_bytes()
        .iter()
        .rev()
        .take_while(|&&b| b == b'=')
        .count();
    if padding > 2 || capacity.saturating_sub(padding) as u64 > max {
        return Err(budget_error());
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(capacity.saturating_sub(padding))
        .map_err(io_error)?;
    let groups = value.as_bytes().as_chunks::<4>().0;
    for (index, group) in groups.iter().enumerate() {
        let last = index + 1 == groups.len();
        let a = digit(group[0])?;
        let b = digit(group[1])?;
        let c = if last && group[2] == b'=' {
            0
        } else {
            digit(group[2])?
        };
        let d = if last && group[3] == b'=' {
            0
        } else {
            digit(group[3])?
        };
        if group[2] == b'=' && (group[3] != b'=' || b & 15 != 0)
            || group[3] == b'=' && group[2] != b'=' && c & 3 != 0
        {
            return Err(XorError::message("模型base64非canonical尾部"));
        }
        bytes.push(a << 2 | b >> 4);
        if group[2] != b'=' {
            bytes.push(b << 4 | c >> 2);
        }
        if group[3] != b'=' {
            bytes.push(c << 6 | d);
        }
    }
    Ok((bytes, mime.to_string()))
}
fn digit(value: u8) -> XorResult<u8> {
    match value {
        b'A'..=b'Z' => Ok(value - b'A'),
        b'a'..=b'z' => Ok(value - b'a' + 26),
        b'0'..=b'9' => Ok(value - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(XorError::message("模型base64字符无效")),
    }
}
fn percent(value: &[u8]) -> XorResult<Vec<u8>> {
    let mut output = Vec::new();
    output.try_reserve_exact(value.len()).map_err(io_error)?;
    let mut index = 0;
    while index < value.len() {
        if value[index] == b'%' {
            let pair = value
                .get(index + 1..index + 3)
                .ok_or_else(|| XorError::message("模型URI转义截断"))?;
            output.push(hex(pair[0])? * 16 + hex(pair[1])?);
            index += 3;
        } else {
            output.push(value[index]);
            index += 1;
        }
    }
    Ok(output)
}
fn hex(value: u8) -> XorResult<u8> {
    match value {
        b'0'..=b'9' => Ok(value - b'0'),
        b'a'..=b'f' => Ok(value - b'a' + 10),
        b'A'..=b'F' => Ok(value - b'A' + 10),
        _ => Err(XorError::message("模型URI转义无效")),
    }
}
