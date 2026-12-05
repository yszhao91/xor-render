mod resources;
pub use resources::*;
use xor_xsl::shader_module::ShaderModuleOverrideValue;

/// 原共同核解释override；Host不复制名称/ID/默认值或数值转换规则。
#[derive(Debug, Clone)]
pub struct ComputeProgramRequest {
    pub entry: String,
    pub overrides: Vec<ShaderModuleOverrideValue>,
}
/// Buffer地址用途；Texture/Sampler由同一typed Binding资源enum承载。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComputeBufferKind {
    Uniform,
    Storage,
    /// 仅用作真实vertex slice，不能伪装成Shader storage binding。
    Vertex,
    /// 仅用作真实index slice；格式由draw显式给定。
    Index,
}
/// 本次执行的独立buffer版本；未初始化尾部填零，slot不是GPU身份。
#[derive(Debug, Clone)]
pub struct ComputeBufferInput {
    pub slot: u32,
    pub kind: ComputeBufferKind,
    pub size: u64,
    pub initial: Vec<u8>,
}
/// 字节范围由实际entry布局及设备验证，不能用另一个buffer的局部编号代替来源。
#[derive(Debug, Clone, Copy)]
pub struct ComputeBinding {
    pub group: u32,
    pub binding: u32,
    pub resource: ComputeBindingResource,
}
/// 一次有界GPU→CPU复制范围，offset/size均以字节计。
#[derive(Debug, Clone, Copy)]
pub struct ComputeReadRange {
    pub buffer_slot: u32,
    pub offset: u64,
    pub size: u64,
}
/// 首片每执行一次直接dispatch；新plan生成新资源，旧编码仍读旧版本。
#[derive(Debug, Clone, Default)]
pub struct ComputeDispatchRequest {
    pub buffers: Vec<ComputeBufferInput>,
    pub bindings: Vec<ComputeBinding>,
    pub workgroups: [u32; 3],
    pub readback: Vec<ComputeReadRange>,
    pub textures: Vec<ComputeTextureInput>,
    pub samplers: Vec<ComputeSamplerInput>,
    pub texture_readback: Vec<ComputeTextureReadRange>,
}
pub(super) const MAX_BUFFERS: usize = 64;
pub(super) const MAX_READBACKS: usize = 16;
pub(super) const MAX_BUFFER_BYTES: u64 = 16 << 20;
pub(super) const MAX_READBACK_BYTES: u64 = 1 << 20;

/// 同一资源数据的请求期只读视图；不复制Vec、GPU句柄或计费Owner。
#[derive(Debug, Clone, Copy)]
pub struct ShaderResourceInputs<'a> {
    pub buffers: &'a [ComputeBufferInput],
    pub textures: &'a [ComputeTextureInput],
    pub samplers: &'a [ComputeSamplerInput],
}
impl<'a> From<&'a ComputeDispatchRequest> for ShaderResourceInputs<'a> {
    fn from(r: &'a ComputeDispatchRequest) -> Self {
        Self {
            buffers: &r.buffers,
            textures: &r.textures,
            samplers: &r.samplers,
        }
    }
}
