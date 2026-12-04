//! 编码一次分配精确wire容量；不经过RGBE/half，不改变原floatbits或再次应用曝光。
use super::super::EnvironmentPayload;
use super::{
    metadata, size_for, wire, EnvironmentPayloadLimits, Error, DIGEST_DOMAIN, HEADER_BYTES, MAGIC,
    VERSION,
};
use sha2::{Digest, Sha256};

/// 大包装配可先取得精确长度，拒绝额度时无需创建环境编码副本。
pub fn encoded_environment_payload_byte_len(
    payload: &EnvironmentPayload,
    limits: EnvironmentPayloadLimits,
) -> Result<u64, Error> {
    let bytes = size_for(
        payload.width(),
        payload.height(),
        payload.metadata(),
        limits,
    )?;
    limits.admit(
        bytes,
        limits.decoded_bytes(payload.width(), payload.height())?,
        metadata::encoded_len(payload.metadata())?,
        false,
    )?;
    Ok(bytes)
}

/// 验证尺寸、元数据与阶段额度后编码完整规范RGBA32F；原像素位模式和曝光不变。
pub fn encode_environment_payload(
    payload: &EnvironmentPayload,
    limits: EnvironmentPayloadLimits,
) -> Result<Vec<u8>, Error> {
    let size = encoded_environment_payload_byte_len(payload, limits)?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(usize::try_from(size).map_err(|_| Error::CapacityOverflow)?)
        .map_err(wire::allocation)?;
    bytes.extend_from_slice(MAGIC);
    wire::u32(&mut bytes, VERSION);
    wire::u32(&mut bytes, 0);
    wire::u32(&mut bytes, payload.width());
    wire::u32(&mut bytes, payload.height());
    wire::u64(&mut bytes, metadata::encoded_len(payload.metadata())?);
    wire::u64(
        &mut bytes,
        limits.decoded_bytes(payload.width(), payload.height())?,
    );
    bytes.extend_from_slice(&[0; 32]);
    metadata::write(&mut bytes, payload.metadata());
    for pixel in payload.rgba32f() {
        for component in pixel {
            bytes.extend_from_slice(&component.to_bits().to_le_bytes());
        }
    }
    let mut hasher = Sha256::new();
    hasher.update(DIGEST_DOMAIN);
    hasher.update(&bytes[..40]);
    hasher.update(&bytes[HEADER_BYTES as usize..]);
    bytes[40..72].copy_from_slice(&hasher.finalize());
    Ok(bytes)
}

/// 只重建受限小元数据，取得同codec解码policy的真实目录容量；不创建整wire或像素Vec。
/// 原头解析Vec capacity可能不同，不能冒称其容量就是运行包重建所有者的费用。
pub fn encoded_environment_payload_decoded_bytes(
    payload: &EnvironmentPayload,
    limits: EnvironmentPayloadLimits,
) -> Result<u64, Error> {
    encoded_environment_payload_byte_len(payload, limits)?;
    let size = metadata::encoded_len(payload.metadata())?;
    let mut encoded = Vec::new();
    encoded
        .try_reserve_exact(usize::try_from(size).map_err(|_| Error::CapacityOverflow)?)
        .map_err(wire::allocation)?;
    metadata::write(&mut encoded, payload.metadata());
    let rebuilt = metadata::read(&encoded)?;
    limits
        .decoded_bytes(payload.width(), payload.height())?
        .checked_add(metadata::dynamic_bytes(&rebuilt)?)
        .ok_or(Error::CapacityOverflow)
}
