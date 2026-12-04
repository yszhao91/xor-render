//! 原键序和完整三插值载荷；Cubic存in/value/out，不假装Linear。
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelAnimationInterpolation {
    Step,
    Linear,
    CubicSpline,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelAnimationTarget {
    Translation,
    Rotation,
    Scale,
    /// 同目标node的完整原序权重，不按名字或当前值截断。
    Weights,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModelAnimationValues {
    /// 每键N个值；Cubic为in[N]/value[N]/out[N]，N由目标node唯一确定。
    Scalars(Vec<f32>),
    Vec3(Vec<[f32; 3]>),
    Vec4(Vec<[f32; 4]>),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAnimationSampler {
    pub source_index: u32,
    pub interpolation: ModelAnimationInterpolation,
    pub times: Vec<f32>,
    pub values: ModelAnimationValues,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAnimationChannel {
    pub node: u32,
    pub sampler: u32,
    pub target: ModelAnimationTarget,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAnimationClip {
    pub source_index: u32,
    /// 重复/空名字可合法，索引才是身份。
    pub name: String,
    pub samplers: Vec<ModelAnimationSampler>,
    pub channels: Vec<ModelAnimationChannel>,
}
