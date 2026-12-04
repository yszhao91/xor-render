//! 同一模型的indexed动态源；名称不作骨骼/动画身份。
use serde::{Deserialize, Serialize};
mod clip;
mod node;
mod skin;
pub use clip::{
    ModelAnimationChannel, ModelAnimationClip, ModelAnimationInterpolation, ModelAnimationSampler,
    ModelAnimationTarget, ModelAnimationValues,
};
pub use node::{ModelDynamicNode, ModelNodeTransform};
pub use skin::{ModelJointBounds, ModelSkin, ModelSkinBinding, ModelSkinVertex};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDynamicScene {
    /// 原导入统一尺度只在pose/model-root消费一次，bind-space不烘。
    pub import_scale: f32,
    pub nodes: Vec<ModelDynamicNode>,
    pub skins: Vec<ModelSkin>,
    pub clips: Vec<ModelAnimationClip>,
}
