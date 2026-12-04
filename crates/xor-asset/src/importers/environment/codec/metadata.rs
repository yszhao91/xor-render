//! 保存原曝光文本和所有f64位模式；只解释已冻结Rec709/D65编码相对radiance。
use super::super::{EnvironmentColorimetry, EnvironmentRadianceUnit};
use super::{
    wire::{self, Reader},
    EnvironmentMetadata, Error,
};

pub(super) fn validate(metadata: &EnvironmentMetadata) -> Result<(), Error> {
    let values = metadata.exposure_values();
    let encoded = metadata.exposure_encoded();
    if values.len() != encoded.len() {
        return Err(Error::InvalidPayload("曝光值与原文本目录长度不一致"));
    }
    let mut product = 1.0_f64;
    for (&value, text) in values.iter().zip(encoded) {
        let parsed = text.parse::<f64>().ok();
        if !text.is_ascii()
            || text.is_empty()
            || text.len() > 4096
            || text.trim() != text
            || !value.is_finite()
            || value <= 0.0
            || parsed.map(f64::to_bits) != Some(value.to_bits())
        {
            return Err(Error::InvalidPayload(
                "曝光必须为有限正数且原文本与f64位模式相符",
            ));
        }
        product *= value;
        if !product.is_finite() || product <= 0.0 {
            return Err(Error::InvalidPayload("曝光顺序乘积溢出或下溢"));
        }
    }
    if product.to_bits() != metadata.exposure_product().to_bits() {
        return Err(Error::InvalidPayload("曝光乘积与原顺序值不一致"));
    }
    match (metadata.colorimetry(), metadata.declared_primaries()) {
        (EnvironmentColorimetry::AssumedLinearRec709D65, None) => {}
        (EnvironmentColorimetry::DeclaredLinearRec709D65, Some(values)) => {
            let expected = [0.64, 0.33, 0.30, 0.60, 0.15, 0.06, 0.3127, 0.3290];
            if values
                .iter()
                .zip(expected)
                .any(|(a, b)| !a.is_finite() || (*a - b).abs() > 1e-6)
            {
                return Err(Error::Unsupported("环境冷载荷仅支持Rec709/D65声明原色"));
            }
        }
        _ => return Err(Error::InvalidPayload("环境色彩解释与原色声明不一致")),
    }
    Ok(())
}

pub(super) fn encoded_len(metadata: &EnvironmentMetadata) -> Result<u64, Error> {
    validate(metadata)?;
    u32::try_from(metadata.exposure_values().len()).map_err(|_| Error::CapacityOverflow)?;
    let mut size = 20_u64
        + if metadata.declared_primaries().is_some() {
            64
        } else {
            0
        };
    for text in metadata.exposure_encoded() {
        size = size
            .checked_add(12)
            .and_then(|n| n.checked_add(text.len() as u64))
            .ok_or(Error::CapacityOverflow)?;
    }
    Ok(size)
}

pub(super) fn dynamic_bytes(metadata: &EnvironmentMetadata) -> Result<u64, Error> {
    let count = metadata.exposure_values.capacity() as u64;
    let mut size = count
        .checked_mul(8)
        .and_then(|n| {
            n.checked_add(
                (metadata.exposure_encoded.capacity() as u64)
                    .checked_mul(std::mem::size_of::<String>() as u64)?,
            )
        })
        .ok_or(Error::CapacityOverflow)?;
    for text in metadata.exposure_encoded() {
        size = size
            .checked_add(text.capacity() as u64)
            .ok_or(Error::CapacityOverflow)?;
    }
    Ok(size)
}

pub(super) fn write(out: &mut Vec<u8>, metadata: &EnvironmentMetadata) {
    wire::u32(out, metadata.payload_version());
    out.push(match metadata.colorimetry() {
        EnvironmentColorimetry::AssumedLinearRec709D65 => 0,
        EnvironmentColorimetry::DeclaredLinearRec709D65 => 1,
    });
    out.push(match metadata.radiance_unit() {
        EnvironmentRadianceUnit::EncodedRelativeRadiance => 0,
    });
    out.push(u8::from(metadata.declared_primaries().is_some()));
    out.push(0);
    wire::u32(out, metadata.exposure_values().len() as u32);
    wire::f64(out, metadata.exposure_product());
    if let Some(values) = metadata.declared_primaries() {
        for value in values {
            wire::f64(out, value);
        }
    }
    for (&value, text) in metadata
        .exposure_values()
        .iter()
        .zip(metadata.exposure_encoded())
    {
        wire::f64(out, value);
        wire::u32(out, text.len() as u32);
        out.extend_from_slice(text.as_bytes());
    }
}

pub(super) fn read(bytes: &[u8]) -> Result<EnvironmentMetadata, Error> {
    let mut reader = Reader::new(bytes);
    if reader.u32()? != 1 {
        return Err(Error::Unsupported("未知环境语义版本"));
    }
    let colorimetry = match reader.u8()? {
        0 => EnvironmentColorimetry::AssumedLinearRec709D65,
        1 => EnvironmentColorimetry::DeclaredLinearRec709D65,
        _ => return Err(Error::Unsupported("未知环境色彩解释")),
    };
    if reader.u8()? != 0 {
        return Err(Error::Unsupported("未知环境radiance单位"));
    }
    let primaries = match reader.u8()? {
        0 => false,
        1 => true,
        _ => return Err(Error::InvalidPayload("原色存在标记不是canonical bool")),
    };
    if reader.u8()? != 0 {
        return Err(Error::InvalidPayload("环境元数据保留位非零"));
    }
    let count = reader.u32()? as usize;
    let product = reader.f64()?;
    let declared_primaries = if primaries {
        let mut values = [0.0; 8];
        for value in &mut values {
            *value = reader.f64()?;
        }
        Some(values)
    } else {
        None
    };
    // 每项至少有f64+u32+一个文本byte；不让恶意count先触发大型Vec分配。
    if count > reader.remaining() / 13 {
        return Err(Error::InvalidPayload("曝光目录数量超过实际段长度"));
    }
    let (mut values, mut encoded) = (Vec::new(), Vec::new());
    values.try_reserve_exact(count).map_err(wire::allocation)?;
    encoded.try_reserve_exact(count).map_err(wire::allocation)?;
    for _ in 0..count {
        values.push(reader.f64()?);
        let length = reader.u32()?;
        if length == 0 || length > 4096 {
            return Err(Error::InvalidPayload("曝光原文本长度无效"));
        }
        let text = std::str::from_utf8(reader.take(u64::from(length))?)
            .map_err(|_| Error::InvalidPayload("环境元数据不是有效UTF8"))?;
        let mut owned = String::new();
        owned
            .try_reserve_exact(text.len())
            .map_err(wire::allocation)?;
        owned.push_str(text);
        encoded.push(owned);
    }
    reader.finish()?;
    let metadata = EnvironmentMetadata {
        colorimetry,
        exposure_values: values,
        exposure_encoded: encoded,
        exposure_product: product,
        declared_primaries,
    };
    validate(&metadata)?;
    Ok(metadata)
}
