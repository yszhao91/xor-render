//! 法线贴图退化UV与生成数值零方向的显式冷策略/诊断；不冒充作者切线。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTangentPolicy {
    /// 保留严格来源门禁：normal贴图的Mikk缺值不能悄悄修复。
    #[default]
    Strict,
    /// 仅允许有效几何、精确零UV面积的Mikk缺角继承或明确几何补全。
    CompleteUvDegenerate,
    /// 另允许单一PN/UV贡献的生成零方向用f64作者UV导数恢复；不重算健康Mikk。
    CompleteGeneratedDegenerate,
}
impl ModelTangentPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::CompleteUvDegenerate => "complete_uv_degenerate",
            Self::CompleteGeneratedDegenerate => "complete_generated_degenerate",
        }
    }
}
impl std::str::FromStr for ModelTangentPolicy {
    type Err = XorError;
    fn from_str(value: &str) -> XorResult<Self> {
        match value {
            "strict" => Ok(Self::Strict),
            "complete_uv_degenerate" => Ok(Self::CompleteUvDegenerate),
            "complete_generated_degenerate" => Ok(Self::CompleteGeneratedDegenerate),
            _ => Err(XorError::message("未知模型切线策略")),
        }
    }
}

/// 只统计normal贴图的生成缺角/数值恢复；无贴图几何基沿原路径且计数为零。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelTangentDiagnostics {
    pub policy: ModelTangentPolicy,
    pub missing_corners: u32,
    pub inherited_corners: u32,
    pub completed_corners: u32,
    /// 与Mikk None独立统计；旧typed v2未保存此字段时为零。
    #[serde(default, skip_serializing_if = "zero")]
    pub precision_recovered_corners: u32,
}

fn zero(value: &u32) -> bool {
    *value == 0
}
impl ModelTangentDiagnostics {
    pub(super) fn validate(self, corners: usize) -> XorResult<()> {
        if u64::from(self.missing_corners) + u64::from(self.precision_recovered_corners)
            > corners as u64
            || self.inherited_corners.checked_add(self.completed_corners)
                != Some(self.missing_corners)
            || (self.policy == ModelTangentPolicy::Strict && self.missing_corners != 0)
            || (self.policy != ModelTangentPolicy::CompleteGeneratedDegenerate
                && self.precision_recovered_corners != 0)
        {
            return Err(XorError::message("模型切线诊断计数/策略不一致"));
        }
        Ok(())
    }
}
