//! Mask唯一显式覆盖语义；历史作者/包未声明时保持固定阈值。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialMaskCoverage {
    #[default]
    HardCutoff,
    /// 原cutoff二值遮罩的过滤面积概率，不是Blend透明度。
    AreaHash,
}
impl MaterialMaskCoverage {
    /// 旧默认序列化省略该字段，保持历史作者文档字节形状。
    pub fn is_hard_cutoff(&self) -> bool {
        *self == Self::HardCutoff
    }
    /// 导入选项唯一规范拼写，未知值不能回落为HardCutoff。
    pub fn from_metadata(value: Option<&str>) -> XorResult<Self> {
        match value {
            None | Some("hard_cutoff") => Ok(Self::HardCutoff),
            Some("area_hash") => Ok(Self::AreaHash),
            _ => Err(XorError::message(
                "mask_coverage必须为hard_cutoff或area_hash",
            )),
        }
    }
    /// 默认不增加作者键，显式新模式进入原Cook选项身份。
    pub const fn metadata_value(self) -> Option<&'static str> {
        match self {
            Self::HardCutoff => None,
            Self::AreaHash => Some("area_hash"),
        }
    }
}
