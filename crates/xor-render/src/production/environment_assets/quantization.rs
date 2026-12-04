//! 仅构造时执行half2.7.1 nearest舍入；存小端位模式并独立记录RGB量化误差。
use super::EnvironmentAssetError;
use half::{f16, slice::HalfFloatSliceExt};
use std::sync::Arc;
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EnvironmentQuantization {
    pub rgb_sample_count: u64,
    pub nonzero_rgb_samples: u64,
    pub underflow_rgb_samples: u64,
    pub max_absolute_error: f32,
    pub max_relative_error: f32,
    pub rms_absolute_error: f64,
}
/// 临时工作按实际分量缩小；保证最小载荷也满足6M≤24N，而非固定24KiB。
pub(super) fn work_components(pixel_count: usize) -> Result<usize, EnvironmentAssetError> {
    pixel_count
        .checked_mul(4)
        .map(|components| components.min(4096))
        .ok_or(EnvironmentAssetError::CapacityOverflow)
}
pub(super) fn pack(
    rgba: &[[f32; 4]],
) -> Result<(Arc<[u8]>, EnvironmentQuantization), EnvironmentAssetError> {
    let bytes = rgba
        .len()
        .checked_mul(8)
        .ok_or(EnvironmentAssetError::CapacityOverflow)?;
    let work_len = work_components(rgba.len())?;
    let components = bytemuck::cast_slice::<[f32; 4], f32>(rgba);
    let mut output = Vec::with_capacity(bytes);
    let mut stats = EnvironmentQuantization::default();
    let mut sum_squared = 0.0;
    // 源16N+输出8N+两工作Vec(2M+4M)≤48N；不更改原CPU准入额。
    let mut halves = vec![f16::ZERO; work_len];
    let mut rounded = vec![0.0_f32; work_len];
    if work_len != 0 {
        for chunk in components.chunks(work_len) {
            let count = chunk.len();
            halves[..count].convert_from_f32_slice(chunk);
            halves[..count].convert_to_f32_slice(&mut rounded[..count]);
            // 4096为4的倍数，原pixel/RGB顺序跨块保持；尾部只读有效前缀。
            for (axis, value) in chunk.iter().copied().enumerate() {
                output.extend_from_slice(&halves[axis].to_bits().to_le_bytes());
                if axis % 4 == 3 {
                    continue;
                }
                stats.rgb_sample_count += 1;
                if value != 0.0 {
                    stats.nonzero_rgb_samples += 1;
                    stats.underflow_rgb_samples += u64::from(rounded[axis] == 0.0);
                }
                let error = (value - rounded[axis]).abs();
                // 有限非负sum加+0不改变位模式；非零误差仍按原序f32→f64累计。
                if error != 0.0 {
                    stats.max_absolute_error = stats.max_absolute_error.max(error);
                    sum_squared += f64::from(error).powi(2);
                    if value != 0.0 {
                        stats.max_relative_error = stats.max_relative_error.max(error / value);
                    }
                }
            }
        }
    }
    if stats.rgb_sample_count != 0 {
        stats.rms_absolute_error = (sum_squared / stats.rgb_sample_count as f64).sqrt();
    }
    // Vec→Arc会分配并复制；先退两工作Vec，发布阶段仅16N+8N+8N=32N。
    drop(halves);
    drop(rounded);
    Ok((output.into(), stats))
}
