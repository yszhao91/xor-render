//! XORHGT01唯一codec；borrowed全验证成功后才创建大Arc。
use super::{payload::invalid, HeightfieldLimits, HeightfieldPayload};
use sha2::{Digest, Sha256};
use xor_base::XorResult;

/// 借用原字节的完整预检结果，未复制像素。
pub struct HeightfieldProbe<'a> {
    pub width: u32,
    pub height: u32,
    pub heights_le: &'a [u8],
    pub source_digest: [u8; 32],
}
impl HeightfieldProbe<'_> {
    pub fn decoded_bytes(&self) -> u64 {
        self.heights_le.len() as u64
    }
}
pub fn probe_heightfield_payload(
    bytes: &[u8],
    limits: HeightfieldLimits,
) -> XorResult<HeightfieldProbe<'_>> {
    if bytes.len() < 48 || &bytes[..8] != b"XORHGT01" {
        return Err(invalid("高度载荷magic/header无效"));
    }
    let width = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let height = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let length = limits.checked_bytes(width, height, 1)?;
    if bytes.len() as u64
        != length
            .checked_add(48)
            .ok_or_else(|| invalid("高度长度溢出"))?
    {
        return Err(invalid("高度长度或尾部无效"));
    }
    let source_digest: [u8; 32] = bytes[16..48].try_into().unwrap();
    let heights_le = &bytes[48..];
    for word in heights_le.as_chunks::<4>().0 {
        if !f32::from_bits(u32::from_le_bytes(*word)).is_finite() {
            return Err(invalid("高度载荷包含非有限值"));
        }
    }
    let mut hash = Sha256::new();
    hash.update(&bytes[8..16]);
    hash.update(heights_le);
    let actual: [u8; 32] = hash.finalize().into();
    if actual != source_digest {
        return Err(invalid("高度摘要不匹配"));
    }
    Ok(HeightfieldProbe {
        width,
        height,
        heights_le,
        source_digest,
    })
}
pub fn encoded_heightfield_payload_byte_len(
    payload: &HeightfieldPayload,
    limits: HeightfieldLimits,
) -> XorResult<u64> {
    limits
        .checked_bytes(payload.width(), payload.height(), 2)?
        .checked_add(48)
        .ok_or_else(|| invalid("高度wire容量溢出"))
}
pub fn encode_heightfield_payload(
    payload: &HeightfieldPayload,
    limits: HeightfieldLimits,
) -> XorResult<Vec<u8>> {
    let count = usize::try_from(encoded_heightfield_payload_byte_len(payload, limits)?)
        .map_err(|_| invalid("高度wire超过主机地址"))?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(count)
        .map_err(|_| invalid("高度wire分配失败"))?;
    output.extend_from_slice(b"XORHGT01");
    output.extend_from_slice(&payload.width().to_le_bytes());
    output.extend_from_slice(&payload.height().to_le_bytes());
    output.extend_from_slice(&payload.source_digest());
    for value in payload.heights() {
        output.extend_from_slice(&value.to_bits().to_le_bytes());
    }
    Ok(output)
}
pub fn decode_heightfield_payload(
    bytes: &[u8],
    limits: HeightfieldLimits,
) -> XorResult<HeightfieldPayload> {
    let plan = probe_heightfield_payload(bytes, limits)?;
    limits.checked_bytes(plan.width, plan.height, 3)?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(plan.heights_le.len() / 4)
        .map_err(|_| invalid("高度decode分配失败"))?;
    values.extend(
        plan.heights_le
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| f32::from_bits(u32::from_le_bytes(*word))),
    );
    HeightfieldPayload::from_heights(plan.width, plan.height, values.into(), limits)
}
