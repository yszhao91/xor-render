//! 原task额度与唯一borrowed codec闭合；长期24WH与Vec/Arc准备峰值分开。
use super::super::{RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits};
use xor_asset::{LightmapPayloadLimits, LightmapPayloadReadPlan};
pub(in crate::production::asset_package) fn codec_limits(
    limits: Limits,
    retained: u64,
) -> LightmapPayloadLimits {
    LightmapPayloadLimits {
        max_manifest_bytes: limits.max_metadata_bytes.min(65536),
        max_receivers: limits.max_asset_records.min(4096),
        max_cpu_peak_bytes: limits.max_decoded_payload_bytes.min(1 << 30),
        retained_source_bytes: retained,
        ..Default::default()
    }
}
pub(in crate::production::asset_package) fn decoded_bytes(
    plan: &LightmapPayloadReadPlan<'_>,
) -> Result<u64, Error> {
    plan.decoded_bytes()
        .checked_add((plan.rgba32f_bytes().len() as u64) / 2)
        .ok_or_else(|| Error::invalid("光照图", "", "decoded容量溢出"))
}
pub(in crate::production::asset_package) fn source_bytes(
    source: &crate::production::RenderLightmapAsset,
    limits: Limits,
) -> Result<u64, Error> {
    // 唯一codec规范目录重建容量，不拿作者Vec.capacity冒充重建capacity。
    let decoded = xor_asset::encoded_lightmap_payload_decoded_bytes(
        source.payload(),
        codec_limits(limits, 0),
    )
    .map_err(|e| Error::invalid("光照图", source.key(), e))?;
    decoded
        .checked_add(source.rgba16f_le().len() as u64)
        .ok_or_else(|| Error::invalid("光照图", source.key(), "decoded容量溢出"))
}
