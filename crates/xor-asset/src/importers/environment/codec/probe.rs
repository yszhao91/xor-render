//! 编码字节的受限借用预检：验证全部floatbits与digest，不创建像素Vec/Arc。
use super::super::{validation, EnvironmentMetadata};
use super::{
    metadata, wire::Reader, EnvironmentPayloadLimits, Error, DIGEST_DOMAIN, HEADER_BYTES, MAGIC,
    VERSION,
};
use sha2::{Digest, Sha256};

/// 只借原编码像素；元数据目录受64KiB上限，不能篡改已验证原字节。
#[derive(Debug)]
pub struct EnvironmentPayloadProbe<'a> {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) metadata: EnvironmentMetadata,
    pub(super) pixels: &'a [u8],
    pub(super) metadata_bytes: u64,
    encoded_bytes: u64,
    metadata_dynamic_bytes: u64,
}
impl EnvironmentPayloadProbe<'_> {
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn metadata(&self) -> &EnvironmentMetadata {
        &self.metadata
    }
    /// 每分量IEEE f32 LE原位模式；借用bytes可能未对齐，不提供裸f32引用。
    pub fn rgba32f_bytes(&self) -> &[u8] {
        self.pixels
    }
    pub fn decoded_bytes(&self) -> u64 {
        self.pixels.len() as u64
    }
    pub fn encoded_bytes(&self) -> u64 {
        self.encoded_bytes
    }
    /// 动态f64数组、String目录行与文本逻辑字节；inline元数据字段不重复收费。
    pub fn metadata_dynamic_bytes(&self) -> u64 {
        self.metadata_dynamic_bytes
    }
}

/// 严格检查段长、摘要、元数据与全部像素；仅分配有限小目录，像素借用原输入。
pub fn probe_environment_payload(
    bytes: &[u8],
    limits: EnvironmentPayloadLimits,
) -> Result<EnvironmentPayloadProbe<'_>, Error> {
    limits.encoded(bytes.len() as u64)?;
    let mut reader = Reader::new(bytes);
    if reader.take(8)? != MAGIC {
        return Err(Error::InvalidPayload("缺少XORENV01环境载荷标记"));
    }
    if reader.u32()? != VERSION {
        return Err(Error::Unsupported("未知XORENV环境载荷版本"));
    }
    if reader.u32()? != 0 {
        return Err(Error::InvalidPayload("环境载荷flags必须为零"));
    }
    let (width, height) = (reader.u32()?, reader.u32()?);
    let (metadata_bytes, pixel_bytes) = (reader.u64()?, reader.u64()?);
    let decoded_bytes = limits.decoded_bytes(width, height)?;
    if pixel_bytes != decoded_bytes {
        return Err(Error::InvalidPayload("RGBA32F段长与尺寸不一致"));
    }
    let total = HEADER_BYTES
        .checked_add(metadata_bytes)
        .and_then(|n| n.checked_add(pixel_bytes))
        .ok_or(Error::CapacityOverflow)?;
    if total != bytes.len() as u64 {
        return Err(Error::InvalidPayload("环境载荷总段长不精确"));
    }
    limits.admit_probe(total, metadata_bytes)?;
    let expected_digest = reader.take(32)?;
    let metadata_raw = reader.take(metadata_bytes)?;
    let pixels = reader.take(pixel_bytes)?;
    reader.finish()?;
    let mut hasher = Sha256::new();
    hasher.update(DIGEST_DOMAIN);
    hasher.update(&bytes[..40]);
    hasher.update(metadata_raw);
    hasher.update(pixels);
    let actual_digest: [u8; 32] = hasher.finalize().into();
    if actual_digest.as_slice() != expected_digest {
        return Err(Error::InvalidPayload("环境载荷SHA256不匹配"));
    }
    let metadata = metadata::read(metadata_raw)?;
    for (pixel, raw) in pixels.as_chunks::<16>().0.iter().enumerate() {
        let mut values = [0.0; 4];
        for (value, component) in values.iter_mut().zip(raw.as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*component);
        }
        match validation::samples(&[values]) {
            Ok(()) => {}
            Err(Error::InvalidSample { component, .. }) => {
                return Err(Error::InvalidSample { pixel, component })
            }
            Err(other) => return Err(other),
        }
    }
    let metadata_dynamic_bytes = metadata::dynamic_bytes(&metadata)?;
    Ok(EnvironmentPayloadProbe {
        width,
        height,
        metadata,
        pixels,
        metadata_bytes,
        encoded_bytes: total,
        metadata_dynamic_bytes,
    })
}
