//! 序列化边界也重新验证来源版本与颜色空间，不能靠 private 字段当证明。
use super::{
    TextureAlphaFilter as Alpha, TextureMipProvenance, TextureMipRecipe as Recipe,
    TextureNormalY as Y,
};
use xor_base::{XorError, XorResult};
impl Recipe {
    /// 颜色消费实际 srgb，数据和法线必须线性；Legacy 不改变历史合同。
    pub fn validate_srgb(self, srgb: bool) -> XorResult<()> {
        if let Self::Color { alpha } = self {
            alpha.validate()?;
        }
        if srgb && matches!(self, Self::LinearData | Self::TangentNormal { .. }) {
            return Err(XorError::message(
                "数据/法线 mip 配方要求 srgb=false，不能静默改写作者色彩空间",
            ));
        }
        Ok(())
    }
}
impl TextureMipProvenance {
    /// 构造固定 v1 的显式配方证据；Legacy 用 None 表示。
    pub fn v1(recipe: Recipe) -> XorResult<Self> {
        if recipe == Recipe::LegacyBytes
            || matches!(
                recipe,
                Recipe::Color {
                    alpha: Alpha::CutoffCoverage { .. } | Alpha::MaskAreaProbability { .. }
                }
            )
        {
            return Err(XorError::message(
                "Legacy/coverage mip 不能创建 v1 provenance",
            ));
        }
        Ok(Self { version: 1, recipe })
    }
    /// 按真实算法选择来源版本；coverage 参数永远不能伪装成 v1。
    pub fn for_recipe(recipe: Recipe) -> XorResult<Self> {
        match recipe {
            Recipe::Color {
                alpha: alpha @ Alpha::CutoffCoverage { .. },
            } => {
                alpha.validate()?;
                Ok(Self { version: 2, recipe })
            }
            Recipe::Color {
                alpha: alpha @ Alpha::MaskAreaProbability { .. },
            } => {
                alpha.validate()?;
                Ok(Self { version: 3, recipe })
            }
            _ => Self::v1(recipe),
        }
    }
    /// 实际配方版本；未知版本在冷预检拒绝。
    pub fn version(self) -> u16 {
        self.version
    }
    /// 作者输入语义；所有已导入 Normal 的实际链已转换成 +Y。
    pub fn recipe(self) -> Recipe {
        self.recipe
    }
    /// 将包括 serde 来源的公共值与实际色彩空间配对。
    pub fn validate(self, srgb: bool) -> XorResult<()> {
        if Self::for_recipe(self.recipe)?.version != self.version {
            return Err(XorError::message("mip provenance 版本或显式配方无效"));
        }
        self.recipe.validate_srgb(srgb)
    }
    /// 单权威 wire 标签；调用前冷边界必须验证 provenance。
    pub fn wire_tag(self) -> u8 {
        match self.recipe {
            Recipe::Color {
                alpha: Alpha::Independent,
            } => 1,
            Recipe::Color {
                alpha: Alpha::StraightWeighted,
            } => 2,
            Recipe::Color {
                alpha: Alpha::CutoffCoverage { .. },
            } => 6,
            Recipe::Color {
                alpha: Alpha::MaskAreaProbability { .. },
            } => 7,
            Recipe::LinearData => 3,
            Recipe::TangentNormal {
                source_y: Y::Positive,
            } => 4,
            Recipe::TangentNormal {
                source_y: Y::Negative,
            } => 5,
            Recipe::LegacyBytes => 0,
        }
    }
    /// 拒绝未知 wire 版本/标签，不重新解释未来算法。
    pub fn from_wire(version: u16, tag: u8) -> XorResult<Self> {
        if version != 1 {
            return Err(XorError::message("mip provenance 版本不受支持"));
        }
        Self::v1(match tag {
            1 => Recipe::Color {
                alpha: Alpha::Independent,
            },
            2 => Recipe::Color {
                alpha: Alpha::StraightWeighted,
            },
            3 => Recipe::LinearData,
            4 => Recipe::TangentNormal {
                source_y: Y::Positive,
            },
            5 => Recipe::TangentNormal {
                source_y: Y::Negative,
            },
            _ => return Err(XorError::message("mip provenance 标签不受支持")),
        })
    }
    /// v2 标签只接受完整原参数；未知版本/标签以及畸形位值均拒绝。
    pub fn from_wire_coverage(
        version: u16,
        tag: u8,
        cutoff_bits: u32,
        alpha_factor_bits: u32,
    ) -> XorResult<Self> {
        if version != 2 || tag != 6 {
            return Err(XorError::message("alpha coverage wire版本/标签无效"));
        }
        Self::for_recipe(Recipe::Color {
            alpha: Alpha::CutoffCoverage {
                cutoff_bits,
                alpha_factor_bits,
            },
        })
    }
    /// v3概率来源必须保完整原位参数，不能把v2修正alpha重新解释为概率。
    pub fn from_wire_probability(
        version: u16,
        tag: u8,
        cutoff_bits: u32,
        alpha_factor_bits: u32,
    ) -> XorResult<Self> {
        if version != 3 || tag != 7 {
            return Err(XorError::message("alpha面积概率wire版本/标签无效"));
        }
        Self::for_recipe(Recipe::Color {
            alpha: Alpha::MaskAreaProbability {
                cutoff_bits,
                alpha_factor_bits,
            },
        })
    }
    /// 仅 v2 在标签后追加8B；原 v1 来源布局逐字节保持。
    pub fn wire_parameters(self) -> Option<[u8; 8]> {
        let Recipe::Color {
            alpha:
                Alpha::CutoffCoverage {
                    cutoff_bits,
                    alpha_factor_bits,
                }
                | Alpha::MaskAreaProbability {
                    cutoff_bits,
                    alpha_factor_bits,
                },
        } = self.recipe
        else {
            return None;
        };
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&cutoff_bits.to_le_bytes());
        bytes[4..].copy_from_slice(&alpha_factor_bits.to_le_bytes());
        Some(bytes)
    }
}
