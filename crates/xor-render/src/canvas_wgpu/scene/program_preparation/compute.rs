//! Compute只借原作者计数器，旧encoded持有的PSO不会先退款。
use super::{
    super::{material_programs::ProgramCapacityLease, SceneRenderer},
    budget::CreationReceipt,
};
use crate::canvas_wgpu::CanvasRenderError;
impl SceneRenderer {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn compute_test_live_programs(&self) -> u32 {
        self.pipelines.author_programs.counter.live()
    }
    pub(in crate::canvas_wgpu) fn reserve_compute_program(
        &mut self,
    ) -> Result<ProgramCapacityLease, CanvasRenderError> {
        let other = self
            .prepared_program_families_with_author_count(0)
            .pipelines(self.legacy_programs());
        let counter = &self.pipelines.author_programs.counter;
        let prepared = other.saturating_add(counter.live());
        self.program_budget
            .admit_counts(prepared, 1, self.config.scene_optional_pipeline_limit)?;
        counter.reserve(other, 1, self.config.scene_optional_pipeline_limit)
    }
    pub(in crate::canvas_wgpu) fn owns_compute_program(
        &self,
        capacity: &ProgramCapacityLease,
    ) -> bool {
        capacity.belongs_to(&self.pipelines.author_programs.counter)
    }
    pub(in crate::canvas_wgpu) fn observe_compute_program(&mut self, cpu_ns: u64, failed: bool) {
        self.program_budget.observe(cpu_ns, failed);
        self.diagnostics.scene_programs = self.program_budget.snapshot(
            self.prepared_program_families(),
            self.legacy_programs(),
            self.config.scene_optional_pipeline_limit,
            CreationReceipt {
                pipelines: u32::from(!failed),
                cpu_ns,
            },
        );
    }
}
