//! 所有长度/工作额度先于元数据与完整像素分配；未知语义/损坏源严格拒绝。
use super::{DOMAIN, HEADER, MAGIC};
use crate::importers::lightmap::{
    error, manifest::parse_manifest, LightmapManifest, LightmapPayloadLimits,
};
use crate::EnvironmentMetadata;
use sha2::{Digest, Sha256};
use xor_base::XorResult;

/// 实际wire的借用计划；像素仍借bytes，into/decode只从同一验证源产生typed。
pub struct LightmapPayloadReadPlan<'a> {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: &'a [u8],
    pub(super) manifest: LightmapManifest,
    pub(super) metadata: EnvironmentMetadata,
    decoded_bytes: u64,
    wire_bytes: u64,
}
impl LightmapPayloadReadPlan<'_> {
    /// 原二维源宽度，单位为像素。
    pub fn width(&self) -> u32 {
        self.width
    }
    /// 原二维源高度，单位为像素。
    pub fn height(&self) -> u32 {
        self.height
    }
    /// 像素与实际小目录的typed逻辑容量，尚未分配完整像素。
    pub fn decoded_bytes(&self) -> u64 {
        self.decoded_bytes
    }
    /// 借用完整验证过的LE32F段，不生成第二大型Vec。
    pub fn rgba32f_bytes(&self) -> &[u8] {
        self.pixels
    }
    /// 只读已验证的小型receiver目录。
    pub fn manifest(&self) -> &LightmapManifest {
        &self.manifest
    }
    /// 只读已验证RGBE元数据，曝光仅作来源记录。
    pub fn metadata(&self) -> &EnvironmentMetadata {
        &self.metadata
    }
    /// 消费同一个borrowed预检目录；不第二次parse/clone大型元数据。
    pub fn into_payload(self, limits: LightmapPayloadLimits) -> XorResult<crate::LightmapPayload> {
        let pixels_bytes = limits.pixel_bytes(self.width, self.height)?;
        let small = self
            .decoded_bytes
            .checked_sub(pixels_bytes)
            .ok_or_else(|| error("lightmap预检目录容量失配"))?;
        limits.admit(self.wire_bytes, pixels_bytes, small, 2)?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(self.pixels.len() / 16)
            .map_err(|e| error(e.to_string()))?;
        for sample in self.pixels.as_chunks::<16>().0 {
            pixels.push(std::array::from_fn(|i| {
                f32::from_le_bytes(
                    sample[i * 4..i * 4 + 4]
                        .try_into()
                        .expect("同预检完整float"),
                )
            }));
        }
        crate::LightmapPayload::from_rgba32f(
            self.width,
            self.height,
            pixels.into(),
            self.manifest,
            self.metadata,
            limits,
        )
    }
}
pub fn probe_lightmap_payload(
    bytes: &[u8],
    limits: LightmapPayloadLimits,
) -> XorResult<LightmapPayloadReadPlan<'_>> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err(error("lightmap冷银行签名/头长度无效"));
    }
    let word = |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("完整头"));
    if word(8) != 1 {
        return Err(error("未知lightmap E/π冷版本"));
    }
    let (width, height) = (word(12), word(16));
    let (manifest_len, metadata_len) = (u64::from(word(20)), u64::from(word(24)));
    let pixel_bytes = u64::from_le_bytes(bytes[28..36].try_into().expect("完整像素长度"));
    let expected_pixels = limits.pixel_bytes(width, height)?;
    if pixel_bytes != expected_pixels {
        return Err(error("lightmap像素段长度与WH不符"));
    }
    limits.small_bytes(manifest_len)?;
    limits.small_bytes(metadata_len)?;
    let small = manifest_len
        .checked_add(metadata_len)
        .ok_or_else(|| error("lightmap小目录溢出"))?;
    let total = (HEADER as u64)
        .checked_add(small)
        .and_then(|n| n.checked_add(pixel_bytes))
        .ok_or_else(|| error("lightmapwire总长溢出"))?;
    if total != bytes.len() as u64 {
        return Err(error("lightmap段越界/多余尾字节"));
    }
    // 包括原借用wire、typed像素Vec→Arc副本、JSON目录、旧owner；无先分配后拒绝。
    limits.admit(total, pixel_bytes, small, 2)?;
    let manifest_end = HEADER + manifest_len as usize;
    let metadata_end = manifest_end + metadata_len as usize;
    let manifest_wire = &bytes[HEADER..manifest_end];
    let metadata_wire = &bytes[manifest_end..metadata_end];
    let pixels = &bytes[metadata_end..];
    let mut digest = Sha256::new();
    digest.update(DOMAIN);
    digest.update(&bytes[8..36]);
    digest.update(&bytes[HEADER..]);
    if digest.finalize().as_slice() != &bytes[36..68] {
        return Err(error("lightmap完整冷银行摘要失配"));
    }
    for sample in pixels.as_chunks::<16>().0 {
        let rgba = std::array::from_fn(|i| {
            f32::from_le_bytes(sample[i * 4..i * 4 + 4].try_into().expect("完整float"))
        });
        crate::importers::lightmap::payload::validate_pixel(rgba)?;
    }
    let manifest = parse_manifest(manifest_wire, limits)?;
    let metadata = crate::importers::environment::radiance_image::decode_metadata(metadata_wire)
        .map_err(|e| error(e.to_string()))?;
    let metadata_bytes = metadata
        .dynamic_capacity_bytes()
        .map_err(|e| error(e.to_string()))?;
    let decoded_bytes = pixel_bytes
        .checked_add(manifest.dynamic_capacity_bytes()?)
        .and_then(|n| n.checked_add(metadata_bytes))
        .ok_or_else(|| error("lightmapdecoded容量溢出"))?;
    Ok(LightmapPayloadReadPlan {
        width,
        height,
        pixels,
        manifest,
        metadata,
        decoded_bytes,
        wire_bytes: total,
    })
}
