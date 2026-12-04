//! 高度编码的真实联合峰值；唯一源、整包writer与单个临时wire同时保留。
use super::{Error, Limits, Source, SourceBanks, Stats};

const WIRE_HEADER_BYTES: u64 = 48;

/// D含当前H；codec核2H，因此retained扣掉同一H再加writer/metadata/header。
/// 显式低限额与默认1GiB原样使用，数值不是进程RSS。
pub(super) fn codec_limits(
    limits: Limits,
    stats: &Stats,
    metadata_capacity: u64,
    height_bytes: u64,
    writer_capacity: u64,
) -> Result<xor_asset::HeightfieldLimits, Error> {
    let retained = stats
        .decoded_unique_payload_bytes
        .checked_sub(height_bytes)
        .and_then(|n| n.checked_add(writer_capacity))
        .and_then(|n| n.checked_add(metadata_capacity))
        .and_then(|n| n.checked_add(WIRE_HEADER_BYTES));
    let peak = retained.and_then(|n| height_bytes.checked_mul(2).and_then(|h| n.checked_add(h)));
    if height_bytes > limits.max_decoded_payload_bytes
        || peak.is_none_or(|n| n > limits.max_decoded_payload_bytes)
    {
        return Err(Error::invalid(
            "高度源",
            "",
            format!(
                "高度源或联合工作容量超过额度：D={}B，W={}B（wire={}B），M={}B（wire={}B），H={}B，header={}B，peak={:?}B，limit={}B；逻辑容量，非RSS",
                stats.decoded_unique_payload_bytes,
                writer_capacity,
                stats.payload_bytes,
                metadata_capacity,
                stats.metadata_bytes,
                height_bytes,
                WIRE_HEADER_BYTES,
                peak,
                limits.max_decoded_payload_bytes,
            ),
        ));
    }
    Ok(super::super::terrain_budget::codec_limits(
        limits,
        retained.expect("峰值检查已证明联合容量"),
    ))
}

impl SourceBanks<'_> {
    /// 分配writer前和取得actual capacity后各检查一次；多个高度临时wire顺序复用。
    pub(super) fn preflight_heightfields(
        &self,
        limits: Limits,
        stats: &Stats,
        metadata_capacity: u64,
        writer_capacity: u64,
    ) -> Result<(), Error> {
        for source in &self.sources {
            if let Source::Heightfield(height) = source {
                let limits = codec_limits(
                    limits,
                    stats,
                    metadata_capacity,
                    height.logical_bytes(),
                    writer_capacity,
                )?;
                xor_asset::encoded_heightfield_payload_byte_len(height, limits)
                    .map_err(|e| Error::invalid("高度源", "", e))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "heightfield_encoding/tests.rs"]
mod tests;
