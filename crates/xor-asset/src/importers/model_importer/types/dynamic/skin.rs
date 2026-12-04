//! 八影响完整保留；joint目录顺序就是源skin.joints/IBM顺序。
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSkin {
    pub source_index: u32,
    /// 引用nodes目录；不按父先顺序改写源joint顺序。
    pub joints: Vec<u32>,
    pub inverse_bind_matrices: Vec<[[f64; 4]; 4]>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[repr(C)]
pub struct ModelSkinVertex {
    pub joints: [u16; 8],
    pub weights: [f32; 8],
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelJointBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSkinBinding {
    pub skin: u32,
    /// 与面角展开/切线重排后的最终顶点逐行配对。
    pub vertices: Vec<ModelSkinVertex>,
    /// 每joint正权重rest支持集AABB；None说明没有该joint贡献。
    pub joint_bounds: Vec<Option<ModelJointBounds>>,
}
