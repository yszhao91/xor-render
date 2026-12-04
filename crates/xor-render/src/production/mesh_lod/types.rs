//! 资产侧单位明确的 LOD 元数据；选择公式由实际逐视口 GPU 路由消费。

/// 每项引用已有网格；局部坐标空间、子网格次序与材质语义必须与原网格一致。
/// `geometric_error_local` 是每个对应子网格相对原层的双向表面距离上界的最大值，
/// 以原层局部坐标单位表示；禁止用整网格点集距离跨材质槽匹配表面。
/// 子网格可独立选层，因此上述逐槽保证由作者负责，首切片不自动证明。
/// 此标量不证明 UV、法线或材质属性的误差；这些输出质量须另外验收。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RenderMeshLodLevel {
    pub mesh_key: String,
    pub revision: u64,
    pub geometric_error_local: f32,
}

/// 原网格隐式为第零层；`levels` 按由细到粗排列，不包含第零层。
/// 单独序列化此描述不会修改旧 ModelData 的 Cook JSON 格式。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RenderMeshLodChain {
    pub base_mesh_key: String,
    pub base_revision: u64,
    /// 链的独立作者修订；修改层引用或误差时必须提升，不能借原网格修订冒名。
    pub revision: u64,
    pub levels: Vec<RenderMeshLodLevel>,
}

/// 缺少完整、当前修订的链时保留原网格，不能把缺层当作不可见。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshLodFallback {
    MissingChain,
    MissingMesh,
    RevisionMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMeshLodValidationError {
    EmptyKey,
    DuplicateMeshKey,
    DuplicateBaseChain,
    DuplicateLevel,
    InvalidMetric,
    UnorderedMetric,
    InvalidMesh,
    MaterialLayoutMismatch,
    CapacityOverflow,
    CapacityExceeded,
    RevisionCollision,
    InvalidRoute,
}

impl std::fmt::Display for RenderMeshLodValidationError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            Self::EmptyKey => "LOD 网格键不能为空",
            Self::DuplicateMeshKey => "LOD 目录存在歧义的重复网格键",
            Self::DuplicateBaseChain => "同一原网格不能发布多条 LOD 链",
            Self::DuplicateLevel => "LOD 链不能重复引用原网格或其它层",
            Self::InvalidMetric => "LOD 局部几何误差必须有限且非负",
            Self::UnorderedMetric => "LOD 局部几何误差必须非降",
            Self::InvalidMesh => "LOD 引用的实际网格无效",
            Self::MaterialLayoutMismatch => "LOD 子网格次序或材质槽与原网格不一致",
            Self::CapacityOverflow => "LOD 几何容量或地址算术溢出",
            Self::CapacityExceeded => "LOD 几何容量超出设备或地址范围",
            Self::RevisionCollision => "同一 LOD 链修订不能对应不同作者内容",
            Self::InvalidRoute => "LOD 来源范围或实际几何路由无效",
        })
    }
}
impl std::error::Error for RenderMeshLodValidationError {}

impl PartialEq for RenderMeshLodLevel {
    fn eq(&self, other: &Self) -> bool {
        self.mesh_key == other.mesh_key
            && self.revision == other.revision
            && self.geometric_error_local.to_bits() == other.geometric_error_local.to_bits()
    }
}
