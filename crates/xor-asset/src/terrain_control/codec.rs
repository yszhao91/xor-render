//! XORTCL01完整借用验证后再分配；尾字节、不同尺寸和非规范权重明确拒绝。
use super::{limits::invalid, payload, TerrainControlLimits, TerrainControlPayload};
use xor_base::XorResult;
const HEADER: usize = 48;
pub struct TerrainControlProbe<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
    pub source_digest: [u8; 32],
}
pub fn probe_terrain_control_payload(
    bytes: &[u8],
    limits: TerrainControlLimits,
) -> XorResult<TerrainControlProbe<'_>> {
    if bytes.len() < HEADER || &bytes[..8] != b"XORTCL01" {
        return Err(invalid("magic/版本/header无效"));
    }
    let width = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let height = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let raw = limits.checked(width, height, 1, HEADER as u64)?;
    if raw.checked_add(HEADER) != Some(bytes.len()) {
        return Err(invalid("载荷长度或尾部无效"));
    }
    let rgba = &bytes[HEADER..];
    payload::validate_rgba(rgba)?;
    let source_digest = bytes[16..HEADER].try_into().unwrap();
    if payload::digest(width, height, rgba) != source_digest {
        return Err(invalid("摘要不匹配"));
    }
    Ok(TerrainControlProbe {
        width,
        height,
        rgba,
        source_digest,
    })
}
pub fn encoded_terrain_control_payload_byte_len(
    payload: &TerrainControlPayload,
    limits: TerrainControlLimits,
) -> XorResult<u64> {
    let raw = limits.checked(payload.width(), payload.height(), 2, HEADER as u64)?;
    (raw as u64)
        .checked_add(HEADER as u64)
        .ok_or_else(|| invalid("wire容量溢出"))
}
pub fn encode_terrain_control_payload(
    payload: &TerrainControlPayload,
    limits: TerrainControlLimits,
) -> XorResult<Vec<u8>> {
    let count = usize::try_from(encoded_terrain_control_payload_byte_len(payload, limits)?)
        .map_err(|_| invalid("wire超过地址范围"))?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(count)
        .map_err(|_| invalid("wire分配失败"))?;
    bytes.extend_from_slice(b"XORTCL01");
    bytes.extend_from_slice(&payload.width().to_le_bytes());
    bytes.extend_from_slice(&payload.height().to_le_bytes());
    bytes.extend_from_slice(&payload.source_digest());
    bytes.extend_from_slice(payload.rgba());
    Ok(bytes)
}
pub fn decode_terrain_control_payload(
    bytes: &[u8],
    limits: TerrainControlLimits,
) -> XorResult<TerrainControlPayload> {
    let plan = probe_terrain_control_payload(bytes, limits)?;
    // borrowed wire、解码Vec及Arc转换可能同活，提前记全三份而不是分配后查预算。
    limits.checked(plan.width, plan.height, 3, HEADER as u64)?;
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(plan.rgba.len())
        .map_err(|_| invalid("decode分配失败"))?;
    rgba.extend_from_slice(plan.rgba);
    TerrainControlPayload::from_rgba(plan.width, plan.height, rgba.into(), limits)
}
