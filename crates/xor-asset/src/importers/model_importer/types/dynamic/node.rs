//! 完整节点树；目录index和原glTF source index显式分离。
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDynamicNode {
    /// node覆盖mesh默认；无属性时保存全0，空表示该节点没有morph。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub morph_weights: Vec<f32>,
    pub source_index: u32,
    /// 同ModelDynamicScene.nodes目录，不是名字/原source index。
    pub parent: Option<u32>,
    pub local: ModelNodeTransform,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModelNodeTransform {
    Matrix([[f64; 4]; 4]),
    Trs {
        translation: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
    },
}
