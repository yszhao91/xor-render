//! 原整数夹具只投影资源；共同参与者协议由唯一test helper维护。
use super::fixture::Program;
use super::language_support::{self as shared, FrameHold};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::{atomic::AtomicU64, Arc};
use xor_gpu::{GpuContext, GpuFrameEncoder};

pub(super) struct Owner {
    pub buffers: [wgpu::Buffer; 4],
    pub _leases: [ResourceLease; 4],
    pub _program: Arc<Program>,
    pub context: Arc<GpuContext>,
    pub submitted: AtomicU64,
}
impl FrameHold for Owner {
    fn context(&self) -> &Arc<GpuContext> {
        &self.context
    }
    fn submitted(&self) -> &AtomicU64 {
        &self.submitted
    }
}
impl Owner {
    pub fn register(self: &Arc<Self>, frame: &mut GpuFrameEncoder) {
        shared::register(self, frame);
    }
}
