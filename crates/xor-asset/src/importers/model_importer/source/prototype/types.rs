//! 作者选择与来源证明；索引属于同一份已捕获文档，名称不作为唯一身份。
use super::*;
use serde::{Deserialize, Serialize};

/// 查询只读取有界主文档，不把声明目录冒称已 Cook 的真实几何。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelNodeQuery {
    pub source_proof: ImportedSourceProof,
    pub nodes: Vec<ModelNodeSummary>,
}

/// 原始节点的米制变换和目录信息；实际几何尺寸由正式 Cook 验证。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelNodeSummary {
    pub scene_index: u32,
    pub node_index: u32,
    pub name: Option<String>,
    pub ancestor_indices: Vec<u32>,
    pub world_matrix: [[f64; 4]; 4],
    pub mesh_index: Option<u32>,
    pub primitive_count: u32,
    pub material_indices: Vec<Option<u32>>,
    /// None 仅表示节点级静态资格；不替代完整子树、图片或几何 Cook 验证。
    pub static_rejection: Option<String>,
}

/// 原点仅平移，不归一化尺寸、旋转或镜像。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModelPrototypeOrigin {
    Preserve,
    NodeOrigin,
    Explicit { position: [f64; 3] },
}

/// 初版只接受正常文本 glTF；完整子树及祖先变换不能按网格名猜测。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPrototypeRecipe {
    pub version: u32,
    pub scene_index: u32,
    pub node_index: u32,
    pub expected_source_sha256: [u8; 32],
    pub origin: ModelPrototypeOrigin,
}

/// 无文件副作用的发布候选；来源证明必须由发布者在原子提交前重新核实。
#[derive(Debug)]
pub struct ModelPrototypePlan {
    pub destination_project_path: String,
    pub gltf_json: Vec<u8>,
    pub source_proof: ImportedSourceProof,
    pub selected_source_nodes: Vec<u32>,
    pub selected_mesh_occurrence_count: u32,
    pub selected_primitive_count: u32,
    /// 实际捕获外源的项目相对路径；与 glTF 中相对 URI 的写法分开。
    pub external_project_paths: Vec<String>,
}
