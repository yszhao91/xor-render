//! 通用图形首片的真实几何/深度合同；字节输入与GPU寿命仍归原资源Owner。
use super::super::{
    ComputeBinding, ComputeTextureFormat, ComputeTextureReadRange, ShaderResourceInputs,
};
use xor_xsl::shader_module::ShaderModuleOverrideValue;

/// 首片格式通过wgpu映射取得大小，不在Host复制数值格式布局算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsVertexFormat {
    Float32,
    Float32x2,
    Float32x3,
    Float32x4,
}
/// 索引格式决定原index slice偏移及范围的字节步长。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsIndexFormat {
    Uint16,
    Uint32,
}
/// 标准深度比较，首片附件固定为Depth32Float，样本数1。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsCompare {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsDepthState {
    pub write_enabled: bool,
    pub compare: GraphicsCompare,
}
/// 一个location的原GPU vertex格式，offset以字节计。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsVertexAttribute {
    pub shader_location: u32,
    pub format: GraphicsVertexFormat,
    pub offset: u64,
}
/// Vec序号为vertex buffer slot；首片仅每vertex步进，stride以字节计。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicsVertexLayout {
    pub array_stride: u64,
    pub attributes: Vec<GraphicsVertexAttribute>,
}
/// 同一实际BufferOwner的有界只读切片，不是bind-group资源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsVertexBinding {
    pub slot: u32,
    pub buffer_slot: u32,
    pub offset: u64,
    pub size: u64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsDrawKind {
    Vertices {
        first_vertex: u32,
        vertex_count: u32,
    },
    Indexed {
        buffer_slot: u32,
        offset: u64,
        size: u64,
        format: GraphicsIndexFormat,
        first_index: u32,
        index_count: u32,
        base_vertex: i32,
    },
}
/// 一次真实draw；首片每次一个实例，无隐式fullscreen三角替代网格。
#[derive(Debug, Clone)]
pub struct GraphicsDraw {
    pub vertex_buffers: Vec<GraphicsVertexBinding>,
    pub kind: GraphicsDrawKind,
}
/// 状态参与真实PSO身份；buffer值、extent与draw范围不进入程序身份。
#[derive(Debug, Clone)]
pub struct GraphicsProgramRequest {
    pub vertex_entry: String,
    pub fragment_entry: String,
    pub overrides: Vec<ShaderModuleOverrideValue>,
    pub color_format: ComputeTextureFormat,
    pub vertex_layouts: Vec<GraphicsVertexLayout>,
    pub depth: Option<GraphicsDepthState>,
}
/// 各pass独立color，depth存在时必须给有限0..1 clear；scissor为physical pixels。
#[derive(Debug, Clone)]
pub struct GraphicsPassRequest {
    pub bindings: Vec<ComputeBinding>,
    pub target_slot: u32,
    pub scissor: Option<[u32; 4]>,
    pub clear: [f64; 4],
    pub depth_clear: Option<f32>,
    pub draws: Vec<GraphicsDraw>,
}
/// 仍借原一份资源目录；返回plan前完成已收费staging的必要拷贝。
#[derive(Debug, Clone)]
pub struct GraphicsSequenceRequest<'a> {
    pub resources: ShaderResourceInputs<'a>,
    pub readback: &'a [ComputeTextureReadRange],
    pub passes: Vec<GraphicsPassRequest>,
}
