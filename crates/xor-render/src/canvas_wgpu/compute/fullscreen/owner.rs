use super::super::{
    execution::SubmittedExecution,
    images::ImageRead,
    layout::{BindingLayout, SamplingPairs},
    owner::{BufferOwner, ReadRange},
    ComputeReadbackBuffer, ComputeReadbackTexture,
};
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{material_programs::ProgramCapacityLease, targets::AttachmentAllocation},
    uploads::DeferredStaging,
};
use std::sync::{atomic::AtomicU64, Arc, Mutex};
pub(in crate::canvas_wgpu) struct GraphicsOwner {
    pub context: Arc<xor_gpu::GpuContext>,
    pub pipeline: wgpu::RenderPipeline,
    pub layouts: Vec<wgpu::BindGroupLayout>,
    pub bindings: Vec<BindingLayout>,
    pub sampling_pairs: SamplingPairs,
    pub format: super::super::ComputeTextureFormat,
    pub digest: [u8; 32],
    pub layout_signature: [u8; 32],
    pub _capacity: ProgramCapacityLease,
    pub vertex_layouts: Vec<super::GraphicsVertexLayout>,
    pub depth: Option<super::GraphicsDepthState>,
}
/// 显式handle仅保真实PSO及原计费，编译Stage/IR不驻留。
#[derive(Clone)]
pub struct PreparedFullscreenProgram {
    pub(in crate::canvas_wgpu) owner: Arc<GraphicsOwner>,
}
impl PreparedFullscreenProgram {
    pub(in crate::canvas_wgpu) fn same_owner(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
    }
    pub fn digest(&self) -> [u8; 32] {
        self.owner.digest
    }
    pub fn layout_signature(&self) -> [u8; 32] {
        self.owner.layout_signature
    }
}
/// 通用Graphics与旧Fullscreen是同一个handle身份，非第二PSO Owner。
pub use PreparedFullscreenProgram as PreparedGraphicsProgram;
pub(super) struct Pass {
    pub program: Arc<GraphicsOwner>,
    pub bindings: Vec<wgpu::BindGroup>,
    pub target: usize,
    pub scissor: [u32; 4],
    pub clear: wgpu::Color,
    pub depth: Option<usize>,
    pub depth_clear: Option<f32>,
    pub draws: Vec<super::draws::Draw>,
}
pub(super) struct FullscreenOwner {
    pub context: Arc<xor_gpu::GpuContext>,
    pub programs: Vec<Pass>,
    // BindGroup/View先释放，再释放原物理附件/Buffer及其费用；GPU完成前由整体Owner保活。
    pub _views: Vec<wgpu::TextureView>,
    pub _samplers: Vec<wgpu::Sampler>,
    pub uploads: Vec<Arc<Mutex<DeferredStaging>>>,
    pub buffers: Vec<BufferOwner>,
    pub targets: Vec<Arc<AttachmentAllocation>>,
    pub image_reads: Vec<ImageRead>,
    pub staging: Option<wgpu::Buffer>,
    pub cpu_lease: Option<ResourceLease>,
    pub extra_cpu_lease: Option<ResourceLease>,
    pub _staging_lease: Option<ResourceLease>,
    pub graph: crate::production::CompiledProductionGraph,
    pub submitted: AtomicU64,
}
impl SubmittedExecution for FullscreenOwner {
    fn context(&self) -> &Arc<xor_gpu::GpuContext> {
        &self.context
    }
    fn sequence(&self) -> &AtomicU64 {
        &self.submitted
    }
    fn staging(&self) -> Option<&wgpu::Buffer> {
        self.staging.as_ref()
    }
    fn image_reads(&self) -> &[ImageRead] {
        &self.image_reads
    }
    fn buffer_reads(&self) -> &[ReadRange] {
        &[]
    }
    fn cpu_lease(&self) -> Option<&ResourceLease> {
        self.cpu_lease.as_ref()
    }
    fn extra_cpu_lease(&self) -> Option<&ResourceLease> {
        self.extra_cpu_lease.as_ref()
    }
}
/// 有界真实图形pass的一次候选；Ticket仍使用原ComputeTicket的唯一读回实现。
pub struct FullscreenExecutionPlan {
    pub(super) owner: Arc<FullscreenOwner>,
    pub(super) data: Vec<u8>,
    pub(super) outputs: Vec<ComputeReadbackBuffer>,
    pub(super) texture_outputs: Vec<ComputeReadbackTexture>,
}

impl FullscreenExecutionPlan {
    /// 原图实际作者pass数；成功计划至少1，不生成假NoWork像素。
    pub fn pass_count(&self) -> usize {
        self.owner.programs.len()
    }
    /// 已验证计划的真实draw命令数；执行成立仍须encode/submit/readback成功。
    pub fn draw_count(&self) -> usize {
        self.owner.programs.iter().map(|p| p.draws.len()).sum()
    }
}

/// 与旧Fullscreen共享同一执行Owner、图、票据及读回实现。
pub use FullscreenExecutionPlan as GraphicsExecutionPlan;
