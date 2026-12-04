//! 共同提交保活只有一份算法，Compute与全屏任务提供原Owner只读适配。
use super::{execution::SubmittedExecution, owner::ExecutionOwner};
use std::sync::{atomic::Ordering, Arc};
pub(super) struct ExecutionParticipant<T: SubmittedExecution> {
    pub owner: Arc<T>,
}
pub(super) type ComputeParticipant = ExecutionParticipant<ExecutionOwner>;
impl<T: SubmittedExecution + 'static> xor_gpu::GpuFrameParticipant for ExecutionParticipant<T> {
    fn prepare(
        &mut self,
        context: &Arc<xor_gpu::GpuContext>,
        _prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), xor_gpu::GpuFrameSubmitError> {
        if !Arc::ptr_eq(context, self.owner.context()) {
            return Err(xor_gpu::GpuFrameSubmitError::ContextMismatch);
        }
        if self.owner.sequence().load(Ordering::Acquire) != 0 {
            return Err(xor_gpu::GpuFrameSubmitError::Preparation(
                "作者执行已经提交".into(),
            ));
        }
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &xor_gpu::GpuFrameSubmission) {
        assert!(Arc::ptr_eq(receipt.context(), self.owner.context()));
        self.owner
            .sequence()
            .store(receipt.sequence(), Ordering::Release);
        let owner = self.owner.clone();
        xor_gpu::on_queue_work_done(receipt.context().queue(), move || drop(owner));
    }
}
