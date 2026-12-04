//! 诊断PSO也沿原已发布族和作者票据准入，不产生第二程序预算。
use super::super::{SceneRenderer, material_programs::ProgramCapacityLease};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn reserve_diagnostic_program(
        &self,
    ) -> Result<ProgramCapacityLease, String> {
        let counter = &self.pipelines.author_programs.counter;
        let other = self
            .prepared_program_families_with_author_count(0)
            .pipelines(self.legacy_programs());
        counter
            .reserve(other, 1, self.config.scene_optional_pipeline_limit)
            .map_err(|e| e.to_string())
    }
}
