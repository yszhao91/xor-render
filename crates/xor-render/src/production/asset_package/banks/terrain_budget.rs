//! Terrain同原cold限额联合计费，不为高度源或模板另增额度。
use super::super::RenderAssetPackageLimits as Limits;
pub(in crate::production::asset_package) fn codec_limits(
    limits: Limits,
    retained: u64,
) -> xor_asset::HeightfieldLimits {
    xor_asset::HeightfieldLimits {
        max_source_bytes: limits.max_decoded_payload_bytes,
        max_cpu_peak_bytes: limits.max_decoded_payload_bytes,
        retained_source_bytes: retained,
        max_dimension: 4097,
    }
}
