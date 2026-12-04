//! 冷提交/读回只借实际执行Owner；不拥有资源、不建立新执行管理器。
use super::{
    images::ImageRead,
    owner::{ExecutionOwner, ReadRange},
};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::{atomic::AtomicU64, Arc};
pub(super) trait SubmittedExecution: wgpu::WasmNotSendSync {
    fn context(&self) -> &Arc<xor_gpu::GpuContext>;
    fn sequence(&self) -> &AtomicU64;
    fn staging(&self) -> Option<&wgpu::Buffer>;
    fn image_reads(&self) -> &[ImageRead];
    fn buffer_reads(&self) -> &[ReadRange];
    fn cpu_lease(&self) -> Option<&ResourceLease>;
    fn extra_cpu_lease(&self) -> Option<&ResourceLease>;
}
impl SubmittedExecution for ExecutionOwner {
    fn context(&self) -> &Arc<xor_gpu::GpuContext> {
        &self.program.context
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
        &self.reads
    }
    fn cpu_lease(&self) -> Option<&ResourceLease> {
        self._cpu_lease.as_ref()
    }
    fn extra_cpu_lease(&self) -> Option<&ResourceLease> {
        self._extra_cpu_lease.as_ref()
    }
}
