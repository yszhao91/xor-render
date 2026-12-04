//! Probe首次使用原六Cook程序前置到Scene checked事务，后续全局/局部共同复用。
use super::super::{dispatch::DiffuseDispatch, pipeline::CookPipelines, state::EnvironmentState};
use crate::canvas_wgpu::scene::material_programs::ProgramCapacityLease;
use std::sync::Arc;
pub(in crate::canvas_wgpu) struct ProbeCookProgramStage(DiffuseDispatch);
pub(in crate::canvas_wgpu) struct PreparedProbeCookPrograms(Arc<CookPipelines>);
impl ProbeCookProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        6
    }
    pub(in crate::canvas_wgpu) fn prepare(
        self,
        device: &wgpu::Device,
        capacity: ProgramCapacityLease,
    ) -> PreparedProbeCookPrograms {
        assert_eq!(capacity.count(), 6);
        let mut p = CookPipelines::new_with_dispatch(device, self.0);
        p._capacity = Some(capacity);
        PreparedProbeCookPrograms(Arc::new(p))
    }
}
impl EnvironmentState {
    pub(in crate::canvas_wgpu) fn stage_probe_cook_programs(
        &self,
        needed: bool,
    ) -> Option<ProbeCookProgramStage> {
        (needed && self.pipelines.is_none()).then_some(ProbeCookProgramStage(self.diffuse_dispatch))
    }
    pub(in crate::canvas_wgpu) fn publish_probe_cook_programs(
        &mut self,
        p: PreparedProbeCookPrograms,
    ) {
        assert!(self.pipelines.is_none());
        self.pipelines = Some(p.0);
    }
}
