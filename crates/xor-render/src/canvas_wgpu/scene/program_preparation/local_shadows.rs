//! 同批方向/局部候选先联合计数，prepare时再绑定真正共享的Compute Arc。
use super::{
    super::{SceneRenderer, local_shadows::LocalShadowProgramStage},
    SceneProgramDemand,
};
impl SceneRenderer {
    pub(super) fn stage_local_shadow_programs(
        &self,
        demand: SceneProgramDemand,
    ) -> (Option<LocalShadowProgramStage>, u32) {
        let stage = self.local_shadows.stage_programs(
            demand.local_shadows,
            self.config.gpu_visibility && self.shadow_casters_enabled,
            self.indirect_index_mode,
            self.caster_program.as_ref(),
        );
        let shared_future = demand.casters
            && self.caster_program.is_none()
            && self.config.gpu_visibility
            && self.shadow_casters_enabled;
        let count = stage.as_ref().map_or(0, |s| {
            s.pipeline_count() - if shared_future { 4 } else { 0 }
        });
        (stage, count)
    }
}
