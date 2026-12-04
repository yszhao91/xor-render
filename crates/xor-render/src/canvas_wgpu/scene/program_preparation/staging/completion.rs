//! checked创建完成后的原收据与失败观测；不拥有第二预算或发布事务。
use super::super::super::SceneRenderer;
use super::super::{
    budget::CreationReceipt, required_programs::RequiredProgramStage, SceneProgramPlan,
};
use crate::canvas_wgpu::CanvasRenderError;

impl SceneRenderer {
    pub(super) fn finish_staged_programs(
        &mut self,
        started: web_time::Instant,
        candidate: Result<SceneProgramPlan, CanvasRenderError>,
        mut receipt: CreationReceipt,
        optional_pending: bool,
        required: &RequiredProgramStage,
    ) -> Result<SceneProgramPlan, CanvasRenderError> {
        receipt.cpu_ns = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        if optional_pending {
            self.program_budget
                .observe(receipt.cpu_ns, candidate.is_err());
        } else {
            receipt.cpu_ns = 0;
        }
        let required_receipt = self.observe_required_programs(required, candidate.is_err());
        let mut candidate = candidate?;
        candidate.receipt = receipt;
        candidate.required.receipt = required_receipt;
        Ok(candidate)
    }
}
