//! 作者附件使用同池/账本；实际Scope成功后才发布，候选失败不污染缓存。
use super::{
    targets::{AdmittedTargetAllocations, AttachmentRequest, PendingTargetAllocations},
    SceneRenderer,
};
use crate::canvas_wgpu::CanvasRenderError;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_author_targets(
        &mut self,
        requests: Vec<AttachmentRequest>,
    ) -> Result<AdmittedTargetAllocations, CanvasRenderError> {
        AdmittedTargetAllocations::plan_requests(
            &mut self.target_pool,
            &self.target_budget,
            requests,
        )
    }
    pub(in crate::canvas_wgpu) fn commit_author_targets(
        &mut self,
        pending: PendingTargetAllocations,
    ) {
        drop(pending.commit(&mut self.target_pool));
    }
}

#[cfg(test)]
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn test_author_target_pool_snapshot(
        &self,
    ) -> super::targets::AttachmentPoolSnapshot {
        self.target_pool.snapshot()
    }
    pub(in crate::canvas_wgpu) fn test_author_validation_fault(device: &wgpu::Device) {
        super::program_preparation::inject_validation_fault(device, true)
    }
}
