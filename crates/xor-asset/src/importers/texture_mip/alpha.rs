//! 裁剪参数只有一个规范身份；serde 和 wire 入口必须重新验证原位值。
use super::TextureAlphaFilter;
use xor_base::{XorError, XorResult};

impl TextureAlphaFilter {
    /// 面积概率不能复用重缩放coverage；参数仍沿唯一规范阈值校验。
    pub fn mask_area_probability(cutoff: f32, alpha_factor: f32) -> XorResult<Self> {
        let Self::CutoffCoverage {
            cutoff_bits,
            alpha_factor_bits,
        } = Self::cutoff_coverage(cutoff, alpha_factor)?
        else {
            unreachable!()
        };
        Ok(Self::MaskAreaProbability {
            cutoff_bits,
            alpha_factor_bits,
        })
    }
    /// 构造明确裁剪配方；cutoff 超过 factor 是合法的全透明输入，零 cutoff 全通过。
    pub fn cutoff_coverage(cutoff: f32, alpha_factor: f32) -> XorResult<Self> {
        let value = Self::CutoffCoverage {
            cutoff_bits: if cutoff == 0.0 { 0 } else { cutoff.to_bits() },
            alpha_factor_bits: if alpha_factor == 0.0 {
                0
            } else {
                alpha_factor.to_bits()
            },
        };
        value.validate()?;
        Ok(value)
    }

    /// 拒绝非有限值、负数、负零和无效因子；不重新解释未知材质阈值。
    pub fn validate(self) -> XorResult<()> {
        if let Self::CutoffCoverage {
            cutoff_bits,
            alpha_factor_bits,
        }
        | Self::MaskAreaProbability {
            cutoff_bits,
            alpha_factor_bits,
        } = self
        {
            let cutoff = f32::from_bits(cutoff_bits);
            let factor = f32::from_bits(alpha_factor_bits);
            if !cutoff.is_finite()
                || !factor.is_finite()
                || cutoff.is_sign_negative()
                || factor.is_sign_negative()
                || !(0.0..=1.0).contains(&factor)
            {
                return Err(XorError::message(
                    "alpha coverage 阈值/因子不是规范有限非负位值",
                ));
            }
        }
        Ok(())
    }

    /// 最小可通过的 RGBA8 alpha 码；256 表示所有码都被原材质阈值拒绝。
    /// 使用原 f32 因子相乘，保留材质的相等边界，不用近似除法改写阈值。
    pub fn coverage_threshold(self) -> XorResult<Option<u16>> {
        self.validate()?;
        let Self::CutoffCoverage {
            cutoff_bits,
            alpha_factor_bits,
        } = self
        else {
            return Ok(None);
        };
        let cutoff = f32::from_bits(cutoff_bits);
        let factor = f32::from_bits(alpha_factor_bits);
        Ok(Some(
            (0u16..=255)
                .find(|&a| (a as f32 / 255.0) * factor >= cutoff)
                .unwrap_or(256),
        ))
    }
}
