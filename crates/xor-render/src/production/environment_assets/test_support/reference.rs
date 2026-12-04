//! 冻结R19原scalar表达式/循环顺序；只编入测试，作为位码/统计及CPU消融参考。
use super::{EnvironmentAssetError, EnvironmentQuantization};
use half::f16;
use std::sync::Arc;
pub(super) fn pack(
    rgba: &[[f32; 4]],
) -> Result<(Arc<[u8]>, EnvironmentQuantization), EnvironmentAssetError> {
    let bytes = rgba
        .len()
        .checked_mul(8)
        .ok_or(EnvironmentAssetError::CapacityOverflow)?;
    let mut output = Vec::with_capacity(bytes);
    let mut stats = EnvironmentQuantization::default();
    let mut sum_squared = 0.0;
    for pixel in rgba {
        for (axis, value) in pixel.iter().copied().enumerate() {
            let half = f16::from_f32(value);
            output.extend_from_slice(&half.to_bits().to_le_bytes());
            if axis == 3 {
                continue;
            }
            stats.rgb_sample_count += 1;
            let rounded = half.to_f32();
            let error = (value - rounded).abs();
            stats.max_absolute_error = stats.max_absolute_error.max(error);
            sum_squared += f64::from(error).powi(2);
            if value != 0.0 {
                stats.nonzero_rgb_samples += 1;
                stats.underflow_rgb_samples += u64::from(rounded == 0.0);
                stats.max_relative_error = stats.max_relative_error.max(error / value);
            }
        }
    }
    if stats.rgb_sample_count != 0 {
        stats.rms_absolute_error = (sum_squared / stats.rgb_sample_count as f64).sqrt();
    }
    Ok((output.into(), stats))
}
