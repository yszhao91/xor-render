//! 原图面积为目标；只改输出 alpha，下一层继续读未量化、未校正的面积工作链。
use super::color::linear_byte;
use crate::TextureMipRecipe;
use xor_base::{XorError, XorResult};

pub(super) struct Coverage {
    threshold: u16,
    passing: u64,
    source_pixels: u64,
}

impl Coverage {
    pub(super) fn from_source(bytes: &[u8], recipe: TextureMipRecipe) -> XorResult<Option<Self>> {
        let TextureMipRecipe::Color { alpha } = recipe else {
            return Ok(None);
        };
        let Some(threshold) = alpha.coverage_threshold()? else {
            return Ok(None);
        };
        let (pixels, remainder) = bytes.as_chunks::<4>();
        if pixels.is_empty() || !remainder.is_empty() {
            return Err(fail("coverage 原图RGBA容量无效"));
        }
        Ok(Some(Self {
            threshold,
            passing: pixels
                .iter()
                .filter(|p| u16::from(p[3]) >= threshold)
                .count() as u64,
            source_pixels: pixels.len() as u64,
        }))
    }

    /// 每级最多一个8N排序scratch和64次单值位二分。相等 alpha 必须一起跳变，
    /// 最小面积粒度是1/N，1×1不可能表达10%覆盖；零alpha不会凭空变实心。
    pub(super) fn adjust(&self, work: &[[f64; 4]], bytes: &mut [u8]) -> XorResult<()> {
        if work.len().checked_mul(4) != Some(bytes.len()) || work.is_empty() {
            return Err(fail("coverage 工作层与输出容量不同"));
        }
        if self.threshold == 0 || self.threshold == 256 {
            return Ok(());
        }
        let count = work.len() as u64;
        let desired = self
            .passing
            .checked_mul(count)
            .and_then(|n| n.checked_add(self.source_pixels / 2))
            .ok_or_else(|| fail("coverage 目标面积溢出"))?
            / self.source_pixels;
        let mut sorted = Vec::new();
        sorted
            .try_reserve_exact(work.len())
            .map_err(|e| fail(format!("coverage scratch分配失败: {e}")))?;
        for pixel in work {
            if !pixel[3].is_finite() || !(0.0..=1.0).contains(&pixel[3]) {
                return Err(fail("coverage 原工作alpha无效"));
            }
            sorted.push(pixel[3]);
        }
        sorted.sort_unstable_by(f64::total_cmp);
        let positive = sorted.partition_point(|a| *a == 0.0);
        let desired = desired.min(count - positive as u64);
        let (below, above) = if desired == 0 {
            (0.0, 0.0)
        } else {
            let boundary = sorted[sorted.len() - desired as usize];
            // 正有限 f64 的位顺序与数值顺序相同；找到首次通过量化阈值的scale。
            // 不使用无上界搜索，也不假设相邻alpha拥有可分离的float乘法跳点。
            let mut lo = 0u64;
            let mut hi = f64::MAX.to_bits();
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                if u16::from(linear_byte(boundary * f64::from_bits(mid))) >= self.threshold {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            (f64::from_bits(lo.saturating_sub(1)), f64::from_bits(lo))
        };
        let scaled_count = |scale: f64| -> u64 {
            (sorted.len()
                - sorted.partition_point(|a| u16::from(linear_byte(*a * scale)) < self.threshold))
                as u64
        };
        let lower_error = self.error(scaled_count(below), count)?;
        let upper_error = self.error(scaled_count(above), count)?;
        // 相等误差选择较少面积；原量化值已经同样最优时不改变输出。
        let scale = if lower_error <= upper_error {
            below
        } else {
            above
        };
        let original = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| u16::from(p[3]) >= self.threshold)
            .count() as u64;
        if self.error(original, count)? <= lower_error.min(upper_error) {
            return Ok(());
        }
        for (pixel, rgba) in work.iter().zip(bytes.as_chunks_mut::<4>().0) {
            rgba[3] = linear_byte(pixel[3] * scale);
        }
        Ok(())
    }

    fn error(&self, passing: u64, pixels: u64) -> XorResult<u64> {
        let actual = passing
            .checked_mul(self.source_pixels)
            .ok_or_else(|| fail("coverage 实际面积溢出"))?;
        let target = self
            .passing
            .checked_mul(pixels)
            .ok_or_else(|| fail("coverage 参考面积溢出"))?;
        Ok(actual.abs_diff(target))
    }
}

fn fail(value: impl std::fmt::Display) -> XorError {
    XorError::message(value.to_string())
}
