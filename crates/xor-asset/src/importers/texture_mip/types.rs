//! 配方只描述显式颜色/数据/方向语义；默认保持旧字节算法。
use serde::{Deserialize, Serialize};
/// 显式作者 mip 配方；版本由规范化元数据值及 provenance 固定。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextureMipRecipe {
    #[default]
    LegacyBytes,
    Color {
        alpha: TextureAlphaFilter,
    },
    LinearData,
    TangentNormal {
        source_y: TextureNormalY,
    },
}
/// 显式颜色过滤：旧配方保存非预乘RGB，面积概率配方保存线性预乘概率。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextureAlphaFilter {
    Independent,
    StraightWeighted,
    /// v2：按原图裁剪面积修正生成层的 alpha；RGB 始终按原 alpha 加权后除回。
    /// 保存材质原阈值和颜色因子位值，不能降低 cutoff 或猜测资源用途。
    CutoffCoverage {
        cutoff_bits: u32,
        alpha_factor_bits: u32,
    },
    /// v3：原cutoff/factor二值遮罩的面积概率；RGB保存线性颜色乘概率。
    MaskAreaProbability {
        cutoff_bits: u32,
        alpha_factor_bits: u32,
    },
}
/// 作者法线绿通道约定；已导入的全部作者层统一输出 +Y。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextureNormalY {
    Positive,
    Negative,
}
/// 已完成显式过滤的版本证据，不表示 GPU 分配或呈现回执。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureMipProvenance {
    pub(super) version: u16,
    pub(super) recipe: TextureMipRecipe,
}
/// 原纹理冷解码及工作链逻辑容量；不增加任何GPU预算或承诺第三方内部RSS。
#[derive(Debug, Clone, Copy)]
pub struct TextureMipBuildLimits {
    pub max_decoded_bytes: u64,
    pub max_working_bytes: u64,
}
impl Default for TextureMipBuildLimits {
    fn default() -> Self {
        Self {
            max_decoded_bytes: 1 << 30,
            max_working_bytes: 1 << 30,
        }
    }
}
