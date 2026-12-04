//! 原Context全部prepare成功后才标记可读；编码/取消不构成输出事实。
use super::{owner::CaptureOwner, CanvasCaptureError as Error, CanvasFrameCapture};
use std::sync::{atomic::Ordering, Arc};
struct CaptureParticipant {
    owner: Arc<CaptureOwner>,
}
impl CanvasFrameCapture {
    pub(super) fn register(&mut self, frame: &mut xor_gpu::GpuFrameEncoder) -> Result<(), Error> {
        let slot = frame
            .claim_participant(&self.owner)
            .map_err(|e| Error::Readback(e.to_string()))?;
        slot.install(Box::new(CaptureParticipant {
            owner: self.owner.clone(),
        }));
        self.registered = true;
        Ok(())
    }
}
impl xor_gpu::GpuFrameParticipant for CaptureParticipant {
    fn prepare(
        &mut self,
        context: &Arc<xor_gpu::GpuContext>,
        _prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), xor_gpu::GpuFrameSubmitError> {
        if !Arc::ptr_eq(context, &self.owner.context) {
            return Err(xor_gpu::GpuFrameSubmitError::ContextMismatch);
        }
        let state = self
            .owner
            .encoded
            .lock()
            .map_err(|_| xor_gpu::GpuFrameSubmitError::StatePoisoned)?;
        if state.error.is_some()
            || !state.surface
            || !state.sdr
            || state.graph.is_none()
            || self.owner.submitted.load(Ordering::Acquire) != 0
        {
            return Err(xor_gpu::GpuFrameSubmitError::Preparation(
                "输出未完成全部真实Copy/同版图，整帧不提交".into(),
            ));
        }
        // 所有源票据由实际callback传入；不在prepare重新分配、Queue写入或等待。
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &xor_gpu::GpuFrameSubmission) {
        self.owner
            .submitted
            .store(receipt.sequence(), Ordering::Release);
        // 即使宿主立即drop捕获ticket，GPU完成前也不能提早退款。
        let keep = self.owner.clone();
        xor_gpu::on_queue_work_done(receipt.context().queue(), move || drop(keep));
    }
}

struct PreparationParticipant {
    owner: Arc<CaptureOwner>,
}
impl CanvasFrameCapture {
    pub(super) fn retain_preparation(
        &self,
        frame: &mut xor_gpu::GpuFrameEncoder,
    ) -> Result<(), Error> {
        let slot = frame
            .claim_participant(&self.owner)
            .map_err(|e| Error::Readback(e.to_string()))?;
        slot.install(Box::new(PreparationParticipant {
            owner: self.owner.clone(),
        }));
        Ok(())
    }
}
impl xor_gpu::GpuFrameParticipant for PreparationParticipant {
    fn prepare(
        &mut self,
        context: &Arc<xor_gpu::GpuContext>,
        _prelude: &mut wgpu::CommandEncoder,
    ) -> Result<(), xor_gpu::GpuFrameSubmitError> {
        if !Arc::ptr_eq(context, &self.owner.context) {
            return Err(xor_gpu::GpuFrameSubmitError::ContextMismatch);
        }
        Ok(())
    }
    fn submitted(self: Box<Self>, receipt: &xor_gpu::GpuFrameSubmission) {
        let keep = self.owner.clone();
        xor_gpu::on_queue_work_done(receipt.context().queue(), move || drop(keep));
    }
}
