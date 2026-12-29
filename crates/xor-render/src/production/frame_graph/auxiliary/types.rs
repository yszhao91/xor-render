//! 后端无关的真实附件角色与同一host atlas资格。
use crate::canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect};

/// 实际GPU纹理格式；深度来源与可采样导出不可混为同一种格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuxiliaryGraphFormat {
    Depth32Float,
    R32Float,
    Rgba16Float,
    R32Uint,
    Rg16Uint,
    R8Unorm,
}
impl AuxiliaryGraphFormat {
    /// 当前所有附件均为单mip、单层二维纹理的逻辑像素字节数。
    pub const fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Rgba16Float => 8,
            Self::R8Unorm => 1,
            _ => 4,
        }
    }
}

/// 已获准的实际纹理身份；GPU句柄与计费票据仍归原附件owner。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuxiliaryGraphTexture {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub format: AuxiliaryGraphFormat,
}

/// 逐源绘制的非零对象token目录，实际Storage／Vertex读取覆盖完整容量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuxiliaryGraphBuffer {
    pub allocation_id: u64,
    pub logical_bytes: u64,
    pub usage: AuxiliaryGraphBufferUsage,
}

/// 与真实实例路线一致的token读取用途；不把Vertex回退伪装成Storage。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxiliaryGraphBufferUsage {
    Storage,
    Vertex,
}

/// 一个有效视图在同宿主atlas中的实际附件资格；不是第二套View权威。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxiliaryGraphView {
    pub output_slot: u32,
    pub view_id: String,
    /// 实际宿主纹理尺寸，不能使用局部viewport尺寸推算allocation字节数。
    pub extent: [u32; 2],
    pub rect: PhysicalCanvasRect,
    pub requested: CanvasAuxiliaryOutputs,
    pub source_sample_count: u32,
    pub source_depth: AuxiliaryGraphTexture,
    pub source_normal_roughness: Option<AuxiliaryGraphTexture>,
    pub source_object_id: Option<AuxiliaryGraphTexture>,
    pub source_motion_vectors: Option<AuxiliaryGraphTexture>,
    /// TAA内部预测上一深度，来自实际previous clip。
    pub source_predicted_previous_depth: Option<AuxiliaryGraphTexture>,
    pub depth: Option<AuxiliaryGraphTexture>,
    pub normal_roughness: Option<AuxiliaryGraphTexture>,
    pub object_id: Option<AuxiliaryGraphTexture>,
    pub motion_vectors: Option<AuxiliaryGraphTexture>,
    pub predicted_previous_depth: Option<AuxiliaryGraphTexture>,
}

/// 公开相机深度约定；固定生产域为Reverse，旧标准值保留明确兼容语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxiliaryDepthConvention {
    StandardZeroToOne,
    ReverseZeroToOne,
}

/// 选择最近的实际覆盖样本，等深度取最小序号，所有字段取同一样本。
/// 当前Reverse以非零ID、法线粗糙度w>0或motion.coverage>0判覆盖，合法远面depth0保持属性。
/// 纯深度以depth>0判覆盖，远面和背景均导出0；无覆盖时其余字段为0。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxiliaryResolvePolicy {
    NearestStandardDepthLowestSample,
    NearestReverseDepthLowestSample,
}

/// 单采样直通的运动与预测深度只登记导出角色，其余源与解析结果分别登记。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuxiliaryGraphRole {
    SourceDepth,
    SourceNormalRoughness,
    SourceObjectId,
    SourceMotionVectors,
    SourcePredictedPreviousDepth,
    Depth,
    NormalRoughness,
    ObjectId,
    MotionVectors,
    PredictedPreviousDepth,
}

/// 生产阶段的确定性附件初始化；未绘制区域不会暴露上一帧内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxiliaryGraphClear {
    DepthOne,
    DepthZero,
    Zero,
}

/// 去重后的实际资源访问。仅需解析的源设置 ScreenSurfaceResolve 读取依赖。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuxiliaryGraphAccess {
    pub texture: AuxiliaryGraphTexture,
    pub role: AuxiliaryGraphRole,
    pub extent: [u32; 2],
    pub sample_count: u32,
    pub writer: crate::production::ProductionPass,
    pub clear: AuxiliaryGraphClear,
    pub store: bool,
    pub sampled_by: Option<crate::production::ProductionPass>,
}
