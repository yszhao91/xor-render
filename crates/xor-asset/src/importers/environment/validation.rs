//! 先检查尺寸和checked字节，后读入/分配；RGBE入口与程序化载荷共用数值约束。
use super::{context::check, EnvironmentImportError};
pub(super) fn dimensions(width: u32, height: u32, max: u32) -> Result<(), EnvironmentImportError> {
    if width < 2 || height == 0 || height.checked_mul(2) != Some(width) {
        return Err(EnvironmentImportError::Unsupported(
            "环境全景必须为2:1且宽度至少2",
        ));
    }
    check("HDR全景宽度", u64::from(width), u64::from(max.min(4096)))?;
    check("HDR全景高度", u64::from(height), u64::from(max.min(4096)))
}
pub(super) fn byte_count(
    width: u32,
    height: u32,
    stride: u64,
) -> Result<usize, EnvironmentImportError> {
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|n| n.checked_mul(stride))
        .ok_or(EnvironmentImportError::CapacityOverflow)?;
    usize::try_from(bytes).map_err(|_| EnvironmentImportError::CapacityOverflow)
}
pub(super) fn samples(rgba: &[[f32; 4]]) -> Result<(), EnvironmentImportError> {
    for (pixel, values) in rgba.iter().enumerate() {
        for (component, value) in values.iter().enumerate() {
            if !value.is_finite()
                || *value < 0.0
                || *value > 65504.0
                || (component == 3 && *value != 1.0)
            {
                return Err(EnvironmentImportError::InvalidSample { pixel, component });
            }
        }
    }
    Ok(())
}
