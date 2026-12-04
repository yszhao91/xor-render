//! 有限GPU粒子：原Scene作者、原账本及唯一共同提交参与者。
mod abi;
mod bindings;
mod clock;
mod encoding;
mod history;
mod integration;
mod owner;
mod plan;
mod programs;
pub(in crate::canvas_wgpu) use history::ParticleSubmission;
pub(in crate::canvas_wgpu) use plan::ParticleFramePlan;
pub(in crate::canvas_wgpu) use plan::invalid;
pub(in crate::canvas_wgpu) use programs::{ParticleProgramStage, PreparedParticlePrograms};
use std::sync::Arc;

#[derive(Default)]
pub(in crate::canvas_wgpu) struct ParticleState {
    submitted: Arc<history::ParticleSubmittedState>,
    programs: Option<Arc<programs::ParticlePrograms>>,
    current: Vec<owner::ParticleBatch>,
    pending: Option<ParticleSubmission>,
    /// 真实prepare填写的事实；encode时不冒充已经提交。
    diagnostics: Arc<std::sync::Mutex<crate::production::ParticleDiagnostics>>,
}
impl ParticleState {
    pub(in crate::canvas_wgpu) fn stage_programs(
        &self,
        required: bool,
        samples: u32,
    ) -> Option<ParticleProgramStage> {
        (required && self.programs.is_none()).then_some(ParticleProgramStage { samples })
    }
    pub(in crate::canvas_wgpu) fn prepared_pipeline_count(&self) -> u32 {
        if self.programs.is_some() { 4 } else { 0 }
    }
    pub(in crate::canvas_wgpu) fn publish(&mut self, programs: PreparedParticlePrograms) {
        self.programs = Some(programs.0);
    }
    pub(in crate::canvas_wgpu) fn reset_identity_scope(&mut self) {
        self.submitted = Default::default();
        self.pending = None;
        self.current.clear();
    }
    pub(in crate::canvas_wgpu) fn diagnostics(&self) -> crate::production::ParticleDiagnostics {
        self.diagnostics.lock().expect("粒子诊断锁").clone()
    }
}

#[cfg(test)]
impl ParticleState {
    pub(in crate::canvas_wgpu::scene) fn test_current_buffers(
        &self,
    ) -> Option<
        [(
            &wgpu::Buffer,
            &crate::canvas_wgpu::resource_budget::ResourceLease,
        ); 6],
    > {
        let b = &self.current.first()?.buffers;
        Some(
            [
                &b.input,
                &b.output,
                &b.live,
                &b.indirect,
                &b.control,
                &b.view,
            ]
            .map(|o| (&o.buffer, &o.lease)),
        )
    }
}
