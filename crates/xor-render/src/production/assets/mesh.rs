//! 已导入三角网格与连续子网格校验。
use std::sync::Arc;
#[cfg(test)]
mod contour_tests;
#[cfg(test)]
mod native_tests;
mod validation;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderMeshVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub tangent: [f32; 4],
}

/// 已导入、可由场景对象稳定引用的三角网格。
#[derive(Debug, Clone)]
pub struct RenderMeshAsset {
    pub key: String,
    pub revision: u64,
    pub vertices: Arc<[RenderMeshVertex]>,
    pub indices: Arc<[u32]>,
    /// 原始第二套UV；None明确没有集合1，不默默复制UV0。
    pub uv1: Option<Arc<[[f32; 2]]>>,
    pub submeshes: Vec<RenderSubmesh>,
    /// 同Cook动态图与已拼顶点绑定；None保持旧静态语义。
    pub animation: Option<Arc<super::animation::RenderMeshAnimation>>,
}

impl PartialEq for RenderMeshAsset {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.revision == other.revision
            && Arc::ptr_eq(&self.vertices, &other.vertices)
            && Arc::ptr_eq(&self.indices, &other.indices)
            && match (&self.uv1, &other.uv1) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.submeshes == other.submeshes
            && match (&self.animation, &other.animation) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl RenderMeshAsset {
    /// 冷安装借同源图Arc，原Runtime不得重新读模型文件。
    pub fn animation_source(&self) -> Option<&Arc<xor_asset::ModelDynamicScene>> {
        self.animation.as_ref().map(|a| &a.source)
    }
}

/// 一个网格中的独立绘制区间和材质槽。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderSubmesh {
    /// 真实逻辑图元；线列表不产生作者三角面。
    pub primitive: super::RenderPrimitiveBinding,
    /// 显式局部顶点线列表；None 才从三角形生成兼容边，空表表示没有特征边。
    pub edge_indices: Option<Arc<[u32]>>,
    pub index_start: u32,
    pub index_count: u32,
    pub material_slot: u32,
    /// 该基元是否实际提供集合1（共享bank中的占位不算提供）。
    pub uv1_available: bool,
    /// 作者/Mikk切线的原normal坐标集合；动态切换时必须重建框架。
    pub tangent_tex_coord: u32,
    /// 同次Cook捕获的原mesh到烘焙局部空间矩阵；None是未捕获，非单位阵。
    pub volume_transform: Option<xor_asset::ModelVolumeTransform>,
    pub default_material: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMeshValidationError {
    EmptyKey,
    InvalidTopology,
    UnsupportedPrimitive,
    IndexOutOfBounds,
    NonFiniteVertex,
    MissingSubmeshes,
    InvalidSubmesh,
    InvalidEdgeTopology,
    InvalidUv1,
    InvalidVolumeTransform,
    InvalidAnimation,
}

impl std::fmt::Display for RenderMeshValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedPrimitive => formatter.write_str("该原生图元或动态组合尚未支持"),
            Self::InvalidAnimation => formatter.write_str("动态源、权重或基元顶点配对无效"),
            Self::InvalidVolumeTransform => formatter.write_str("体积原节点矩阵必须有限且可逆"),
            Self::InvalidUv1 => formatter.write_str("UV1必须与顶点逐行配对且全部有限"),
            Self::EmptyKey => formatter.write_str("网格资源键不能为空"),
            Self::InvalidTopology => formatter.write_str("网格必须有顶点及有效三角面或显式作者线"),
            Self::IndexOutOfBounds => formatter.write_str("网格索引越界"),
            Self::NonFiniteVertex => formatter.write_str("网格顶点包含非有限数值"),
            Self::MissingSubmeshes => formatter.write_str("网格至少需要一个子网格"),
            Self::InvalidEdgeTopology => formatter.write_str("网格特征边必须是有效的线列表"),
            Self::InvalidSubmesh => formatter.write_str("网格包含越界或非三角形子网格"),
        }
    }
}

impl std::error::Error for RenderMeshValidationError {}
