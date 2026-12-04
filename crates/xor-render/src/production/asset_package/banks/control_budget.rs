//! 控制源沿原冷包联合限额；局部payload硬上界不因整包额度提高。
use super::super::{
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
    RenderAssetPackageStats as Stats,
};

pub(in crate::production::asset_package) fn codec_limits(
    limits: Limits,
    retained: u64,
) -> xor_asset::TerrainControlLimits {
    xor_asset::TerrainControlLimits {
        max_payload_bytes: limits.max_decoded_payload_bytes.min(32 << 20),
        // 这是整包活源+wire的联合门；2049²下三份局部工作仍严格小于原256MiB。
        max_cpu_peak_bytes: limits.max_decoded_payload_bytes,
        retained_source_bytes: retained,
        ..Default::default()
    }
}

pub(in crate::production::asset_package) fn encoding_limits(
    limits: Limits,
    stats: &Stats,
    metadata_capacity: u64,
    source_bytes: u64,
    writer_capacity: u64,
) -> Result<xor_asset::TerrainControlLimits, Error> {
    let retained = stats
        .decoded_unique_payload_bytes
        .checked_sub(source_bytes)
        .and_then(|n| n.checked_add(writer_capacity))
        .and_then(|n| n.checked_add(metadata_capacity));
    let peak = retained.and_then(|n| {
        source_bytes
            .checked_mul(2)
            .and_then(|b| n.checked_add(b))
            .and_then(|n| n.checked_add(48))
    });
    if peak.is_none_or(|n| n > limits.max_decoded_payload_bytes) {
        return Err(Error::invalid(
            "控制源",
            "",
            format!(
                "联合encode容量超额：D={} W={} M={} B={} header=48 peak={peak:?} limit={}（逻辑容量非RSS）",
                stats.decoded_unique_payload_bytes,
                writer_capacity,
                metadata_capacity,
                source_bytes,
                limits.max_decoded_payload_bytes
            ),
        ));
    }
    Ok(codec_limits(limits, retained.expect("已验证联合峰值")))
}
