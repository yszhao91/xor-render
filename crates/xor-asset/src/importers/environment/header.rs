//! 在image::HdrDecoder读头之前按总字节/单行硬上限解析，并只接受明确的色彩与方向。
use super::context::check;
use super::{
    EnvironmentColorimetry, EnvironmentImportContext, EnvironmentImportError, EnvironmentMetadata,
};
use std::io::Read;
pub(super) struct Header {
    pub width: u32,
    pub height: u32,
    pub metadata: EnvironmentMetadata,
    pub canonical: Vec<u8>,
    pub raw_bytes: usize,
}

pub(super) fn read(
    reader: &mut impl Read,
    context: &EnvironmentImportContext,
) -> Result<Header, EnvironmentImportError> {
    let result = read_image(reader, context)?;
    super::validation::dimensions(result.width, result.height, context.max_dimension)?;
    Ok(result)
}

/// 内部二维RGBE头核；环境read仍在返回前严格验证2:1。
pub(super) fn read_image(
    reader: &mut impl Read,
    context: &EnvironmentImportContext,
) -> Result<Header, EnvironmentImportError> {
    let mut total = 0;
    let mut canonical = Vec::new();
    if line(reader, context, &mut total, &mut canonical)? != "#?RADIANCE" {
        return Err(EnvironmentImportError::InvalidHeader(
            "缺少严格RADIANCE签名",
        ));
    }
    let mut metadata = EnvironmentMetadata::default();
    let mut format = false;
    loop {
        let line = line(reader, context, &mut total, &mut canonical)?;
        if line.is_empty() {
            break;
        }
        if line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .filter(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty())
            .ok_or(EnvironmentImportError::InvalidHeader(
                "HDR属性必须为非空key=value",
            ))?;
        let value = value.trim();
        match key.trim() {
            "FORMAT" => {
                if value != "32-bit_rle_rgbe" {
                    return Err(EnvironmentImportError::Unsupported("仅接受32-bit_rle_rgbe"));
                }
                format = true;
            }
            "EXPOSURE" => {
                let exposure = number(value)?;
                if exposure <= 0.0 {
                    return Err(EnvironmentImportError::InvalidHeader(
                        "EXPOSURE必须有限正数",
                    ));
                }
                let product = metadata.exposure_product * exposure;
                if !product.is_finite() || product <= 0.0 {
                    return Err(EnvironmentImportError::InvalidHeader(
                        "EXPOSURE乘积溢出或下溢",
                    ));
                }
                metadata.exposure_values.push(exposure);
                metadata.exposure_encoded.push(value.into());
                metadata.exposure_product = product;
            }
            "COLORCORR" => {
                if numbers::<3>(value)? != [1.0; 3] {
                    return Err(EnvironmentImportError::Unsupported(
                        "首版不支持非单位COLORCORR",
                    ));
                }
            }
            "PRIMARIES" => {
                let values = numbers::<8>(value)?;
                let rec709 = [0.64, 0.33, 0.30, 0.60, 0.15, 0.06, 0.3127, 0.3290];
                if values
                    .iter()
                    .zip(rec709)
                    .any(|(a, b)| (*a - b).abs() > 1e-6)
                {
                    return Err(EnvironmentImportError::Unsupported(
                        "首版仅接受Rec709/D65声明原色",
                    ));
                }
                metadata.colorimetry = EnvironmentColorimetry::DeclaredLinearRec709D65;
                metadata.declared_primaries = Some(values);
            }
            "PIXASPECT" => {
                if number(value)? != 1.0 {
                    return Err(EnvironmentImportError::Unsupported(
                        "全景不支持非单位PIXASPECT",
                    ));
                }
            }
            "GAMMA" | "COLORSPACE" | "COLORIMETRY" | "TRANSFER" => {
                return Err(EnvironmentImportError::Unsupported(
                    "存在不能解释的色彩/传递函数声明",
                ));
            }
            "SOFTWARE" | "VIEW" | "CAPDATE" | "GMT" | "COMMAND" | "OWNER" => {}
            // 不把未知声明当作无害注释；其色彩/单位语义未确定时须显式拒绝。
            _ => return Err(EnvironmentImportError::Unsupported("未识别的HDR属性声明")),
        }
    }
    if !format {
        return Err(EnvironmentImportError::InvalidHeader("缺少RGBE FORMAT属性"));
    }
    let dimensions = line(reader, context, &mut total, &mut canonical)?;
    let parts = dimensions.split_whitespace().collect::<Vec<_>>();
    if parts.len() != 4 || parts[0] != "-Y" || parts[2] != "+X" {
        return Err(EnvironmentImportError::Unsupported(
            "首版仅接受-Y +X扫描方向",
        ));
    }
    let height = parts[1]
        .parse()
        .map_err(|_| EnvironmentImportError::InvalidHeader("HDR高度无效"))?;
    let width = parts[3]
        .parse()
        .map_err(|_| EnvironmentImportError::InvalidHeader("HDR宽度无效"))?;
    if width == 0
        || height == 0
        || width > context.max_dimension.min(4096)
        || height > context.max_dimension.min(4096)
    {
        return Err(EnvironmentImportError::Unsupported(
            "二维HDR尺寸必须为正且不超过4096",
        ));
    }
    Ok(Header {
        width,
        height,
        metadata,
        canonical,
        raw_bytes: usize::try_from(total).map_err(|_| EnvironmentImportError::CapacityOverflow)?,
    })
}

fn line(
    reader: &mut impl Read,
    context: &EnvironmentImportContext,
    total: &mut u64,
    canonical: &mut Vec<u8>,
) -> Result<String, EnvironmentImportError> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = [0];
        if reader.read(&mut byte)? == 0 {
            return Err(EnvironmentImportError::InvalidHeader(
                "HDR头部或尺寸行被截断",
            ));
        }
        *total = total
            .checked_add(1)
            .ok_or(EnvironmentImportError::CapacityOverflow)?;
        check("HDR总头部", *total, context.max_header_bytes)?;
        if byte[0] == b'\n' {
            break;
        }
        check(
            "HDR单行",
            bytes.len() as u64 + 1,
            context.max_header_line_bytes,
        )?;
        bytes.push(byte[0]);
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    if !bytes.is_ascii() {
        return Err(EnvironmentImportError::InvalidHeader("HDR头必须为ASCII"));
    }
    canonical.extend_from_slice(&bytes);
    canonical.push(b'\n');
    String::from_utf8(bytes).map_err(|_| EnvironmentImportError::InvalidHeader("HDR头不是有效UTF8"))
}
fn number(text: &str) -> Result<f64, EnvironmentImportError> {
    text.parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or(EnvironmentImportError::InvalidHeader(
            "HDR元数据数值必须有限",
        ))
}
fn numbers<const N: usize>(text: &str) -> Result<[f64; N], EnvironmentImportError> {
    let mut tokens = text.split_whitespace();
    let mut values = [0.0; N];
    for value in &mut values {
        *value = number(
            tokens
                .next()
                .ok_or(EnvironmentImportError::InvalidHeader("HDR元数据分量不足"))?,
        )?;
    }
    if tokens.next().is_some() {
        return Err(EnvironmentImportError::InvalidHeader("HDR元数据分量过多"));
    }
    Ok(values)
}
