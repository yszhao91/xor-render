//! XORENV01 单权威冷格式；借用预检完成后才创建完整像素所有者。
mod decoding;
mod encoding;
mod limits;
mod metadata;
mod probe;
#[cfg(test)]
mod tests;
mod wire;

pub use decoding::decode_environment_payload;
pub use encoding::{
    encode_environment_payload, encoded_environment_payload_byte_len,
    encoded_environment_payload_decoded_bytes,
};
pub use limits::EnvironmentPayloadLimits;
pub use probe::{probe_environment_payload, EnvironmentPayloadProbe};

use super::{EnvironmentImportError as Error, EnvironmentMetadata};
// 仅供同RGBE二维消费复用原metadata，不扩公开Environment像素逃逸接口。
pub(super) fn encode_hdr_metadata(value: &EnvironmentMetadata) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    let length = metadata::encoded_len(value)?;
    bytes
        .try_reserve_exact(usize::try_from(length).map_err(|_| Error::CapacityOverflow)?)
        .map_err(wire::allocation)?;
    metadata::write(&mut bytes, value);
    Ok(bytes)
}
pub(super) fn decode_hdr_metadata(bytes: &[u8]) -> Result<EnvironmentMetadata, Error> {
    metadata::read(bytes)
}
const MAGIC: &[u8; 8] = b"XORENV01";
const VERSION: u32 = 1;
const HEADER_BYTES: u64 = 72;
const DIGEST_DOMAIN: &[u8] = b"XOR-ENVIRONMENT-PAYLOAD/1\0";

/// Cook在解码前以实际有限头计算将产生的完整冷输出，不能把编码副本当零费用。
pub(super) fn size_for(
    width: u32,
    height: u32,
    metadata: &EnvironmentMetadata,
    limits: EnvironmentPayloadLimits,
) -> Result<u64, Error> {
    let pixels = limits.decoded_bytes(width, height)?;
    let metadata = metadata::encoded_len(metadata)?;
    limits.metadata(metadata)?;
    let total = HEADER_BYTES
        .checked_add(metadata)
        .and_then(|n| n.checked_add(pixels))
        .ok_or(Error::CapacityOverflow)?;
    limits.encoded(total)?;
    Ok(total)
}

pub(in crate::importers::environment) fn validate_metadata(
    metadata: &EnvironmentMetadata,
) -> Result<(), Error> {
    metadata::validate(metadata)
}

/// 同一owned目录的真实Vec/String逻辑容量；不含内联字段/分配器开销或RSS。
pub(in crate::importers::environment) fn metadata_dynamic_capacity_bytes(
    metadata: &EnvironmentMetadata,
) -> Result<u64, Error> {
    metadata::dynamic_bytes(metadata)
}
