//! 可热更新的后处理参数；复用原Bloom数据，不包含需要重建管线的采样模式。
use super::{BloomConfig, ProductionRendererConfig, TonemapOperator};

/// 后处理准入错误；字段名沿原配置合同，调用者可以区分非有限与超出数值域。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PostProcessSettingsError {
    NonFinite {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: f32,
        min: f32,
        max: f32,
    },
}
impl std::fmt::Display for PostProcessSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFinite { field } => write!(f, "后处理{field}必须为有限值"),
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "后处理{field}={value}不在原数值域{min}..={max}"),
        }
    }
}
impl std::error::Error for PostProcessSettingsError {}

/// 曝光以EV表示；Bloom阈值/软膝为原线性HDR域，强度为无量纲权重。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostProcessSettings {
    pub exposure_ev: f32,
    pub tonemap: TonemapOperator,
    pub bloom: BloomConfig,
}
impl Default for PostProcessSettings {
    fn default() -> Self {
        Self::from_config(ProductionRendererConfig::default())
    }
}
impl PostProcessSettings {
    pub(crate) fn from_config(config: ProductionRendererConfig) -> Self {
        Self {
            exposure_ev: config.exposure_ev,
            tonemap: config.tonemap,
            bloom: config.bloom,
        }
    }
    /// 复用原配置数值域，非法输入严格拒绝；关闭Bloom也不吞掉非法作者参数。
    pub fn validate(self) -> Result<Self, PostProcessSettingsError> {
        for (field, value, min, max) in [
            ("exposure_ev", self.exposure_ev, -12., 12.),
            ("bloom.threshold", self.bloom.threshold, 0., 32.),
            ("bloom.knee", self.bloom.knee, 0.001, 8.),
            ("bloom.intensity", self.bloom.intensity, 0., 4.),
        ] {
            if !value.is_finite() {
                return Err(PostProcessSettingsError::NonFinite { field });
            }
            if !(min..=max).contains(&value) {
                return Err(PostProcessSettingsError::OutOfRange {
                    field,
                    value,
                    min,
                    max,
                });
            }
        }
        Ok(self)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn post_settings_keep_original_defaults_and_reject_inactive_invalid_values() {
        let original = ProductionRendererConfig::default();
        let settings = PostProcessSettings::default();
        assert_eq!(settings.exposure_ev, original.exposure_ev);
        assert_eq!(settings.bloom, original.bloom);
        assert_eq!(settings.tonemap, original.tonemap);
        assert!(settings.validate().is_ok());
        for bad in [f32::NAN, f32::INFINITY, -12.01, 12.01] {
            assert!(
                PostProcessSettings {
                    exposure_ev: bad,
                    ..settings
                }
                .validate()
                .is_err()
            );
        }
        let mut bad = settings;
        bad.bloom.enabled = false;
        bad.bloom.knee = 0.;
        assert!(bad.validate().is_err());
    }
}
