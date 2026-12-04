//! glTF morph差值；通道空数组严格代表0，不重解释为缺失作者几何。
use serde::{Deserialize, Serialize};

/// 与完成后的基元顶点同序，TANGENT只有xyz；原w手性不能被差值修改。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelMorphTarget {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub normals: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tangents: Vec<[f32; 3]>,
}

/// 第一能力域的有界上限；实际buffers/原预算可能更早拒绝，绝不截断成功。
pub const MODEL_MORPH_TARGET_LIMIT: usize = 64;
