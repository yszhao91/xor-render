mod image_result;
use super::layout::BindingLayout;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::material_programs::ProgramCapacityLease,
    uploads::DeferredStaging,
};
pub use image_result::ComputeReadbackTexture;
use std::sync::{atomic::AtomicU64, Arc, Mutex};

pub(super) struct ProgramOwner {
    pub context: Arc<xor_gpu::GpuContext>,
    pub pipeline: wgpu::ComputePipeline,
    pub layouts: Vec<wgpu::BindGroupLayout>,
    pub bindings: Vec<BindingLayout>,
    pub entry: String,
    pub digest: [u8; 32],
    pub target: xor_xsl::shader_module::ShaderModuleTarget,
    pub workgroup: [u32; 3],
    pub sampling_pairs: super::layout::SamplingPairs,
    pub layout_signature: [u8; 32],
    pub _capacity: ProgramCapacityLease,
    #[cfg(test)]
    pub buffer_creation_attempts: AtomicU64,
}
/// 显式已准备程序；克隆同一个handle不创建PSO，不拥有Naga IR或整资产目录。
#[derive(Clone)]
pub struct PreparedComputeProgram {
    pub(super) owner: Arc<ProgramOwner>,
}
impl PreparedComputeProgram {
    /// 同一语言摘要可能有不同资源布局；该摘要区分实际BGL合同。
    pub fn layout_signature(&self) -> [u8; 32] {
        self.owner.layout_signature
    }
    pub fn digest(&self) -> [u8; 32] {
        self.owner.digest
    }
    pub fn entry(&self) -> &str {
        &self.owner.entry
    }
    pub fn workgroup_size(&self) -> [u32; 3] {
        self.owner.workgroup
    }
    pub fn target(&self) -> xor_xsl::shader_module::ShaderModuleTarget {
        self.owner.target
    }
}
pub(super) struct BufferOwner {
    pub slot: u32,
    pub logical_size: u64,
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
}
pub(super) struct ReadRange {
    pub buffer_index: usize,
    pub offset: u64,
    pub size: u64,
    pub staging_offset: u64,
    pub cpu_offset: usize,
}
pub(super) struct ExecutionOwner {
    pub program: Arc<ProgramOwner>,
    pub buffers: Vec<BufferOwner>,
    pub images: super::images::ImageOwners,
    pub image_reads: Vec<super::images::ImageRead>,
    pub bindings: Vec<wgpu::BindGroup>,
    pub uploads: Vec<Arc<Mutex<DeferredStaging>>>,
    pub workgroups: [u32; 3],
    pub staging: Option<wgpu::Buffer>,
    pub _staging_lease: Option<ResourceLease>,
    pub _cpu_lease: Option<ResourceLease>,
    pub _extra_cpu_lease: Option<ResourceLease>,
    pub reads: Vec<ReadRange>,
    pub graph: crate::production::CompiledProductionGraph,
    pub submitted: AtomicU64,
}
/// 一次性资源候选；消费进入共同encoder，不自行submit。
pub struct ComputeExecutionPlan {
    pub(super) owner: Option<Arc<ExecutionOwner>>,
    pub(super) data: Vec<u8>,
    pub(super) outputs: Vec<ComputeReadbackBuffer>,
    pub(super) texture_outputs: Vec<ComputeReadbackTexture>,
}
/// 同帧提交后才可启动读回，未提交/取消不发布有效数据。
impl ComputeExecutionPlan {
    pub fn will_execute(&self) -> bool {
        self.owner.is_some()
    }
}
pub struct ComputeTicket {
    pub(super) owner: Option<Arc<dyn super::execution::SubmittedExecution>>,
    pub(super) data: Vec<u8>,
    pub(super) outputs: Vec<ComputeReadbackBuffer>,
    pub(super) texture_outputs: Vec<ComputeReadbackTexture>,
}
/// 原Target CPU凭证跟随结果；只能借字节，不能提走Vec后提前退款。
pub struct ComputeReadback {
    pub(super) executed: bool,
    pub(super) sequence: Option<u64>,
    pub(super) buffers: Vec<ComputeReadbackBuffer>,
    pub(super) textures: Vec<ComputeReadbackTexture>,
}
pub(super) struct ReadbackData {
    pub bytes: Vec<u8>,
    pub _cpu_lease: Option<ResourceLease>,
    pub _extra_cpu_lease: Option<ResourceLease>,
}
pub struct ComputeReadbackBuffer {
    pub(super) slot: u32,
    pub(super) offset: u64,
    pub(super) range: std::ops::Range<usize>,
    pub(super) data: Option<Arc<ReadbackData>>,
}
impl ComputeReadback {
    pub fn executed(&self) -> bool {
        self.executed
    }
    pub fn submission_sequence(&self) -> Option<u64> {
        self.sequence
    }

    pub fn textures(&self) -> &[ComputeReadbackTexture] {
        &self.textures
    }
    pub fn buffers(&self) -> &[ComputeReadbackBuffer] {
        &self.buffers
    }
}
impl ComputeReadbackBuffer {
    pub fn slot(&self) -> u32 {
        self.slot
    }
    pub fn offset(&self) -> u64 {
        self.offset
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data.as_ref().expect("完成读回后才暴露结果").bytes[self.range.clone()]
    }
}

impl std::fmt::Debug for PreparedComputeProgram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedComputeProgram")
            .field("entry", &self.entry())
            .field("digest", &self.digest())
            .field("workgroup", &self.workgroup_size())
            .finish_non_exhaustive()
    }
}
impl std::fmt::Debug for ComputeExecutionPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComputeExecutionPlan")
            .field("will_execute", &self.will_execute())
            .field("readback_ranges", &self.outputs.len())
            .finish_non_exhaustive()
    }
}
impl std::fmt::Debug for ComputeTicket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComputeTicket")
            .field("readback_ranges", &self.outputs.len())
            .finish_non_exhaustive()
    }
}
impl std::fmt::Debug for ComputeReadback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComputeReadback")
            .field("executed", &self.executed())
            .field("submission", &self.submission_sequence())
            .field("buffer_count", &self.buffers.len())
            .finish_non_exhaustive()
    }
}
