//! 作者节点与只读编译结果；编译IR不能绕过类型和拓扑校验反序列化。
use super::{MaterialGraphOperation, MaterialGraphSurfaceOutput};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// 首层只有浮点标量和向量；无隐式扩维、截断或任意矩阵类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialGraphValueType {
    Scalar,
    Vec2,
    Vec3,
    Vec4,
}
impl MaterialGraphValueType {
    /// 现Graph端口只投影公共浮点值类型，不悄悄接纳Bool/整数端口。
    pub(crate) fn from_material_type(value: crate::MaterialParameterType) -> Self {
        use crate::MaterialParameterType as T;
        match value {
            T::F32 => Self::Scalar,
            T::Vec2 => Self::Vec2,
            T::Vec3 => Self::Vec3,
            T::Vec4 => Self::Vec4,
            _ => unreachable!("Graph公共字段目录只声明浮点参数/输出"),
        }
    }
    /// 实际浮点通道数，供严格端口校验与后端生成器共用。
    pub const fn width(self) -> usize {
        match self {
            Self::Scalar => 1,
            Self::Vec2 => 2,
            Self::Vec3 => 3,
            Self::Vec4 => 4,
        }
    }
}

/// 常量保留作者通道值；有限性由同一编译入口验证。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum MaterialGraphValue {
    Scalar(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
}
impl MaterialGraphValue {
    /// 常量的严格端口类型。
    pub const fn value_type(self) -> MaterialGraphValueType {
        match self {
            Self::Scalar(_) => MaterialGraphValueType::Scalar,
            Self::Vec2(_) => MaterialGraphValueType::Vec2,
            Self::Vec3(_) => MaterialGraphValueType::Vec3,
            Self::Vec4(_) => MaterialGraphValueType::Vec4,
        }
    }
    pub(crate) fn finite(self) -> bool {
        match self {
            Self::Scalar(v) => v.is_finite(),
            Self::Vec2(v) => v.iter().all(|v| v.is_finite()),
            Self::Vec3(v) => v.iter().all(|v| v.is_finite()),
            Self::Vec4(v) => v.iter().all(|v| v.is_finite()),
        }
    }
}

/// 稳定作者ID只标识节点，目录顺序不参与连线含义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialGraphNode {
    pub id: u32,
    pub operation: MaterialGraphOperation,
}

/// 纯DAG作者源；世界空间Normal已显式接入，Alpha与WPO仍不属于表面图输出。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialGraph {
    #[serde(deserialize_with = "super::bounded_serde::nodes")]
    pub nodes: Vec<MaterialGraphNode>,
    pub outputs: MaterialGraphSurfaceOutput,
    #[serde(skip_serializing_if = "super::TerrainSampling::is_periodic")]
    pub terrain_sampling: super::TerrainSampling,
    // 弱memo不拥有编译结果，也不进入作者序列化；没有Arc回环或第二状态权威。
    #[serde(skip)]
    pub(super) compiled: std::sync::Mutex<std::sync::Weak<CompiledMaterialGraph>>,
}
impl MaterialGraph {
    /// 以唯一作者节点与输出构造图，编译缓存初始为空。
    pub fn new(nodes: Vec<MaterialGraphNode>, outputs: MaterialGraphSurfaceOutput) -> Self {
        Self {
            nodes,
            outputs,
            terrain_sampling: Default::default(),
            compiled: Default::default(),
        }
    }
}
impl Clone for MaterialGraph {
    fn clone(&self) -> Self {
        Self {
            terrain_sampling: self.terrain_sampling,
            ..Self::new(self.nodes.clone(), self.outputs.clone())
        }
    }
}
impl PartialEq for MaterialGraph {
    fn eq(&self, other: &Self) -> bool {
        self.nodes == other.nodes
            && self.outputs == other.outputs
            && self.terrain_sampling == other.terrain_sampling
    }
}

/// None在父实例中继承；Disabled显式清除；Graph完整替换，不合并节点。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "mode",
    content = "graph",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum MaterialGraphOverride {
    Disabled,
    Graph(Arc<MaterialGraph>),
}

/// 固定首用域与原CPU工作额度；调用者只能收紧，不能抬高硬上界。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialGraphLimits {
    pub max_nodes: usize,
    pub max_samples: usize,
    pub max_depth: usize,
    pub max_working_bytes: u64,
}
impl Default for MaterialGraphLimits {
    fn default() -> Self {
        Self {
            max_nodes: 256,
            max_samples: super::sampling::PHYSICAL_LIMIT,
            max_depth: 64,
            max_working_bytes: 1 << 30,
        }
    }
}

/// 拓扑IR中的引用均为严格前置instruction ordinal，不再是作者ID。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MaterialGraphInstruction {
    pub source_node: u32,
    pub value_type: MaterialGraphValueType,
    pub operation: MaterialGraphOperation,
}

/// 同Cook作者源的不可变编译结果；GPU执行由原Renderer拥有。
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledMaterialGraph {
    pub(super) source: Arc<MaterialGraph>,
    pub(super) instructions: Vec<MaterialGraphInstruction>,
    pub(super) outputs: MaterialGraphSurfaceOutput,
    pub(super) texture_mask: u16,
    pub(super) uses_uv1: bool,
    pub(super) digest: [u8; 32],
    pub(super) logical_bytes: u64,
}
impl CompiledMaterialGraph {
    /// 原不可变作者源；Scene/Runtime只共享，不能由IR反解另一份作者权威。
    pub fn author_graph(&self) -> &Arc<MaterialGraph> {
        &self.source
    }
    /// 只读拓扑指令，所有依赖均已排在消费者前。
    pub fn instructions(&self) -> &[MaterialGraphInstruction] {
        &self.instructions
    }
    /// 实际IR Vec预留容量；冷持有域不能将len预算误当当前capacity。
    pub fn instruction_capacity_bytes(&self) -> xor_base::XorResult<u64> {
        (self.instructions.capacity() as u64)
            .checked_mul(std::mem::size_of::<MaterialGraphInstruction>() as u64)
            .ok_or_else(|| xor_base::XorError::message("材质IR目录容量溢出"))
    }
    /// 输出引用也是编译ordinal；None保持旧有效表面。
    pub fn outputs(&self) -> &MaterialGraphSurfaceOutput {
        &self.outputs
    }
    /// 实际可达Sample使用的固定15槽位图，不能冒充不存在的GPU绑定。
    pub fn texture_mask(&self) -> u16 {
        self.texture_mask
    }
    /// 所有可达IR节点的最坏纹理采样次数；具体GPU消费者可只执行其输出祖先。
    /// 同一ARM节点被权重/PBR多次引用仍只计一次，不是测得的帧时或ALU成本。
    pub fn texture_sample_count(&self) -> usize {
        self.sample_budget().physical
    }
    /// 合并地形控制图等管线额外读取，沿用编译期原查询和物理查询双重上限。
    pub fn accepts_extra_texture_samples(&self, extra: usize) -> bool {
        self.sample_budget()
            .accepts(extra, super::sampling::PHYSICAL_LIMIT)
    }
    /// 材质程序消费同一个不可变图上的采样策略。
    pub fn terrain_sampling(&self) -> super::TerrainSampling {
        self.source.terrain_sampling
    }
    fn sample_budget(&self) -> super::sampling::SampleBudget {
        super::sampling::SampleBudget::count(
            self.instructions.iter().map(|i| &i.operation),
            self.terrain_sampling(),
        )
    }
    /// 实际可达节点是否显式读取UV1；slot自身UV需求仍由材质原目录验证。
    pub fn uses_uv1(&self) -> bool {
        self.uses_uv1
    }
    /// 同图IR身份；不替代原源文件、选项和依赖证明。
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    /// IR和其有界目录的逻辑容量，不是RSS或GPU显存。
    pub fn logical_bytes(&self) -> u64 {
        self.logical_bytes
    }
}
