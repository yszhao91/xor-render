//! 冷codec保持原32F位模式；不从half反推、不改变EXPOSURE或存储尺度。
use super::{metadata_bytes, probe_lightmap_payload, DOMAIN, HEADER, MAGIC};
use crate::importers::lightmap::{error, LightmapPayload, LightmapPayloadLimits};
use sha2::{Digest, Sha256};
use xor_base::XorResult;

fn parts(
    payload: &LightmapPayload,
    limits: LightmapPayloadLimits,
) -> XorResult<(Vec<u8>, Vec<u8>, u64)> {
    payload.manifest().validate(limits)?;
    let pixels = limits.pixel_bytes(payload.width(), payload.height())?;
    // JSON/metadata构造前先按实际目录容量计保守工作，而不是把小wire当免费。
    limits.admit(
        0,
        pixels,
        payload.logical_source_bytes()?.saturating_sub(pixels),
        1,
    )?;
    let manifest = payload.manifest().encoded_json(limits)?;
    let metadata = metadata_bytes(payload.metadata())?;
    limits.small_bytes(manifest.len() as u64)?;
    limits.small_bytes(metadata.len() as u64)?;
    let small = (manifest.len() as u64)
        .checked_add(metadata.len() as u64)
        .ok_or_else(|| error("lightmap小目录wire溢出"))?;
    let total = (HEADER as u64)
        .checked_add(small)
        .and_then(|n| n.checked_add(pixels))
        .ok_or_else(|| error("lightmap编码长度溢出"))?;
    limits.admit(total, pixels, small, 1)?;
    Ok((manifest, metadata, total))
}
pub fn encoded_lightmap_payload_byte_len(
    payload: &LightmapPayload,
    limits: LightmapPayloadLimits,
) -> XorResult<u64> {
    parts(payload, limits).map(|p| p.2)
}
pub fn encode_lightmap_payload(
    payload: &LightmapPayload,
    limits: LightmapPayloadLimits,
) -> XorResult<Vec<u8>> {
    let (manifest, metadata, total) = parts(payload, limits)?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(usize::try_from(total).map_err(|_| error("lightmapwire usize溢出"))?)
        .map_err(|e| error(e.to_string()))?;
    output.extend_from_slice(MAGIC);
    for value in [
        1,
        payload.width(),
        payload.height(),
        manifest.len() as u32,
        metadata.len() as u32,
    ] {
        output.extend_from_slice(&value.to_le_bytes());
    }
    output.extend_from_slice(&((payload.rgba32f().len() as u64) * 16).to_le_bytes());
    output.resize(HEADER, 0);
    output.extend_from_slice(&manifest);
    output.extend_from_slice(&metadata);
    for pixel in payload.rgba32f() {
        for value in pixel {
            output.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut digest = Sha256::new();
    digest.update(DOMAIN);
    digest.update(&output[8..36]);
    digest.update(&output[HEADER..]);
    output[36..68].copy_from_slice(&digest.finalize());
    Ok(output)
}
pub fn decode_lightmap_payload(
    bytes: &[u8],
    limits: LightmapPayloadLimits,
) -> XorResult<LightmapPayload> {
    let plan = probe_lightmap_payload(bytes, limits)?;
    plan.into_payload(limits)
}

/// 原包预付规范重建目录和像素容量；只构造有界小目录，不分配完整wire/像素。
pub fn encoded_lightmap_payload_decoded_bytes(
    payload: &LightmapPayload,
    limits: LightmapPayloadLimits,
) -> XorResult<u64> {
    let (manifest, metadata, _) = parts(payload, limits)?;
    let manifest = crate::importers::lightmap::manifest::parse_manifest(&manifest, limits)?;
    let metadata = crate::importers::environment::radiance_image::decode_metadata(&metadata)
        .map_err(|e| error(e.to_string()))?;
    limits
        .pixel_bytes(payload.width(), payload.height())?
        .checked_add(manifest.dynamic_capacity_bytes()?)
        .and_then(|n| n.checked_add(metadata.dynamic_capacity_bytes().ok()?))
        .ok_or_else(|| error("光照图decoded容量溢出"))
}
