//! 固定源用途；源IO前拒绝sRGB/BC7/任意曝光，不覆写HDR环境作者选项。
use super::super::error;
use crate::ImportOptions;
use std::borrow::Cow;
use xor_base::XorResult;
const KEY: &str = "lightmap_domain";
const DOMAIN: &str = "IndirectDiffuseIrradianceOverPi";
pub(super) fn normalize(value: &ImportOptions) -> XorResult<Cow<'_, ImportOptions>> {
    if value.compression_quality.is_some()
        || value
            .metadata
            .iter()
            .any(|(key, value)| key != KEY || value != DOMAIN)
    {
        return Err(error(
            "lightmap仅接受线性间接E/π，不支持sRGB/BC7/曝光或其他配方",
        ));
    }
    if value.metadata.contains_key(KEY) {
        return Ok(Cow::Borrowed(value));
    }
    let mut normalized = value.clone();
    normalized.metadata.insert(KEY.into(), DOMAIN.into());
    Ok(Cow::Owned(normalized))
}
pub(super) fn validate(value: &ImportOptions) -> XorResult<()> {
    if !matches!(normalize(value)?, Cow::Borrowed(_)) {
        return Err(error("lightmap实际Cook必须消费已规范化用途"));
    }
    Ok(())
}
