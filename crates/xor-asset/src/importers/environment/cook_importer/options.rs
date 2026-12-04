//! 只有已实现的radiance保存策略；不存在隐式压缩、sRGB转换或曝光二次处理。
use super::super::{EnvironmentImportSettings, EnvironmentRadiancePolicy};
use crate::ImportOptions;
use std::borrow::Cow;
use xor_base::{XorError, XorResult};
const KEY: &str = "radiance_policy";
const VALUE: &str = "PreserveEncodedRadiance";

pub(super) fn normalize<'a>(
    options: &'a ImportOptions,
    settings: EnvironmentImportSettings,
) -> XorResult<Cow<'a, ImportOptions>> {
    validate_known(options, settings)?;
    if options.metadata.contains_key(KEY) {
        return Ok(Cow::Borrowed(options));
    }
    let mut normalized = options.clone();
    normalized.metadata.insert(KEY.into(), VALUE.into());
    Ok(Cow::Owned(normalized))
}
pub(super) fn validate(
    options: &ImportOptions,
    settings: EnvironmentImportSettings,
) -> XorResult<()> {
    validate_known(options, settings)?;
    if options.metadata.get(KEY).map(String::as_str) != Some(VALUE) {
        return Err(XorError::message("HDR规范配方缺少实际radiance保存策略"));
    }
    Ok(())
}
fn validate_known(options: &ImportOptions, settings: EnvironmentImportSettings) -> XorResult<()> {
    match settings.radiance_policy {
        EnvironmentRadiancePolicy::PreserveEncodedRadiance => {}
    }
    if options.compression_quality.is_some() {
        return Err(XorError::message("HDR规范RGBA32F不接受未实现的压缩质量"));
    }
    if options
        .metadata
        .iter()
        .any(|(key, value)| key != KEY || value != VALUE)
    {
        return Err(XorError::message("HDR导入包含未知或不支持的配方"));
    }
    Ok(())
}
