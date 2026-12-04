//! 唯一asset codec与原冷银行联合费用；wire、常驻half派生和临时峰值分开。
use super::super::{RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits};
use crate::production::RenderEnvironmentAsset;
use sha2::{Digest, Sha256};
use xor_asset::{EnvironmentPayloadLimits, EnvironmentPayloadProbe};

pub(super) fn codec_limits(limits: Limits) -> EnvironmentPayloadLimits {
    let defaults = EnvironmentPayloadLimits::default();
    EnvironmentPayloadLimits {
        // 运行包联合额度只能收紧原codec单源门，不能放大其元数据/工作峰值边界。
        max_encoded_bytes: limits.max_payload_bytes.min(defaults.max_encoded_bytes),
        max_metadata_bytes: limits.max_metadata_bytes.min(defaults.max_metadata_bytes),
        ..defaults
    }
}
pub(super) fn source_bytes(source: &RenderEnvironmentAsset, limits: Limits) -> Result<u64, Error> {
    // 原Importer的Vec capacity不等于包重建容量；唯一codec只重建受限小metadata预付真实费用。
    let decoded = xor_asset::encoded_environment_payload_decoded_bytes(
        source.payload(),
        codec_limits(limits),
    )
    .map_err(|e| Error::invalid("环境", source.key(), e))?;
    (source.rgba32f().len() as u64)
        .checked_mul(8)
        .and_then(|half| decoded.checked_add(half))
        .ok_or_else(|| Error::invalid("环境", source.key(), "冷载荷容量溢出"))
}
pub(super) fn decoded_bytes(probe: &EnvironmentPayloadProbe<'_>) -> Result<u64, Error> {
    probe
        .decoded_bytes()
        .checked_add(probe.decoded_bytes() / 2)
        .and_then(|n| n.checked_add(probe.metadata_dynamic_bytes()))
        .ok_or_else(|| Error::invalid("环境", "", "冷载荷容量溢出"))
}
pub(super) fn content_id(probe: &EnvironmentPayloadProbe<'_>) -> [u8; 32] {
    let mut hash = Sha256::new();
    // 与既有Render身份前缀严格同义；HALF/metadata摘要不能替代原f32内容身份。
    hash.update(b"XOR_ENV_RGBA32F_LINEAR_REC709_D65_ENCODED_RADIANCE_V1\0");
    hash.update(probe.width().to_le_bytes());
    hash.update(probe.height().to_le_bytes());
    hash.update(probe.rgba32f_bytes());
    hash.finalize().into()
}
