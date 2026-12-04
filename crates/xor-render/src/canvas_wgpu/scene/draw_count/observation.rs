//! 观察者只克隆真实Buffer与同allocation票据；不扩生产usage或伪造ledger身份。
use super::{GpuDrawCount, compute::DrawCountProgram};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::{Arc, Weak};
use xor_gpu::GpuContext;

/// 只有真实缓存/owner能产出的强快照；比较句柄前必须处于同一实际Context。
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct DrawCountProgramSnapshot(Arc<DrawCountProgram>);

impl DrawCountProgramSnapshot {
    pub(super) fn new(program: &Arc<DrawCountProgram>) -> Self {
        Self(Arc::clone(program))
    }

    pub(in crate::canvas_wgpu::scene) fn same_program(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) && self.same_resources(other)
    }

    pub(in crate::canvas_wgpu::scene) fn same_resources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0.context, &other.0.context)
            && self.0.layout == other.0.layout
            && self.0.classify == other.0.classify
            && self.0.scan == other.0.scan
            && self.0.scatter == other.0.scatter
    }

    pub(in crate::canvas_wgpu::scene) fn same_context(&self, context: &Arc<GpuContext>) -> bool {
        Arc::ptr_eq(&self.0.context, context)
    }

    pub(in crate::canvas_wgpu::scene) fn downgrade(&self) -> Weak<DrawCountProgram> {
        Arc::downgrade(&self.0)
    }
}

impl GpuDrawCount {
    pub(in crate::canvas_wgpu::scene) fn test_program(&self) -> DrawCountProgramSnapshot {
        DrawCountProgramSnapshot::new(&self.program)
    }

    pub(in crate::canvas_wgpu::scene) fn test_prepare_cpu_ns(&self) -> u64 {
        self.prepare_cpu_ns
    }

    pub(in crate::canvas_wgpu::scene) fn test_buffers(&self) -> [(wgpu::Buffer, ResourceLease); 7] {
        std::array::from_fn(|index| (self.buffers[index].clone(), self.leases[index].clone()))
    }

    pub(in crate::canvas_wgpu::scene) fn test_source(&self) -> (wgpu::Buffer, ResourceLease) {
        (self.source_args.clone(), self.source_lease.clone())
    }

    pub(in crate::canvas_wgpu::scene) fn test_bindings(&self) -> wgpu::BindGroup {
        self.bindings.clone()
    }
}
