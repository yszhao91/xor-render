//! 缺省/显式 legacy 均不增加 receipt 元数据；新值包含固定算法版本。
use super::{TextureAlphaFilter as Alpha, TextureMipRecipe as Recipe, TextureNormalY as Y};
use xor_base::{XorError, XorResult};
impl Recipe {
    /// 严格解析唯一 mip_recipe 值，不猜文件名或吞掉非法作者字段。
    pub fn from_metadata(value: Option<&str>) -> XorResult<Self> {
        Ok(match value {
            None | Some("legacy") => Self::LegacyBytes,
            Some("color-linear-v1") => Self::Color {
                alpha: Alpha::Independent,
            },
            Some("color-alpha-weighted-v1") => Self::Color {
                alpha: Alpha::StraightWeighted,
            },
            Some("data-linear-v1") => Self::LinearData,
            Some("normal-y-plus-v1") => Self::TangentNormal {
                source_y: Y::Positive,
            },
            Some("normal-y-minus-v1") => Self::TangentNormal {
                source_y: Y::Negative,
            },
            Some(value)
                if value.starts_with("color-alpha-coverage-v2:")
                    || value.starts_with("color-alpha-area-v3:") =>
            {
                let probability = value.starts_with("color-alpha-area-v3:");
                let prefix = if probability {
                    "color-alpha-area-v3:"
                } else {
                    "color-alpha-coverage-v2:"
                };
                let (cutoff, factor) = value
                    .strip_prefix(prefix)
                    .expect("已匹配前缀")
                    .split_once(':')
                    .ok_or_else(|| XorError::message("alpha coverage 元数据参数数量无效"))?;
                let bits = |part: &str| -> XorResult<u32> {
                    if part.len() != 8
                        || !part
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    {
                        return Err(XorError::message(
                            "alpha coverage 必须使用8位小写十六进制位值",
                        ));
                    }
                    u32::from_str_radix(part, 16)
                        .map_err(|_| XorError::message("alpha coverage 位值无效"))
                };
                let cutoff_bits = bits(cutoff)?;
                let alpha_factor_bits = bits(factor)?;
                let alpha = if probability {
                    Alpha::MaskAreaProbability {
                        cutoff_bits,
                        alpha_factor_bits,
                    }
                } else {
                    Alpha::CutoffCoverage {
                        cutoff_bits,
                        alpha_factor_bits,
                    }
                };
                alpha.validate()?;
                Self::Color { alpha }
            }
            Some(_) => return Err(XorError::message("mip_recipe 不是受支持的显式纹理配方")),
        })
    }
    /// 返回规范化身份；Legacy 必须删除键而不是保存一个默认值。
    pub fn metadata_value(self) -> Option<String> {
        let value = match self {
            Self::LegacyBytes => None,
            Self::Color {
                alpha: Alpha::Independent,
            } => Some("color-linear-v1"),
            Self::Color {
                alpha: Alpha::StraightWeighted,
            } => Some("color-alpha-weighted-v1"),
            Self::Color {
                alpha:
                    Alpha::CutoffCoverage {
                        cutoff_bits,
                        alpha_factor_bits,
                    },
            } => {
                return Some(format!(
                    "color-alpha-coverage-v2:{cutoff_bits:08x}:{alpha_factor_bits:08x}"
                ));
            }
            Self::LinearData => Some("data-linear-v1"),
            Self::Color {
                alpha:
                    Alpha::MaskAreaProbability {
                        cutoff_bits,
                        alpha_factor_bits,
                    },
            } => {
                return Some(format!(
                    "color-alpha-area-v3:{cutoff_bits:08x}:{alpha_factor_bits:08x}"
                ));
            }
            Self::TangentNormal {
                source_y: Y::Positive,
            } => Some("normal-y-plus-v1"),
            Self::TangentNormal {
                source_y: Y::Negative,
            } => Some("normal-y-minus-v1"),
        };
        value.map(str::to_owned)
    }
}
