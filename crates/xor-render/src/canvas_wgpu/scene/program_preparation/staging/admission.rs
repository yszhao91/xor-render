//! 原联合数值准入与作者容量；只借一次计数投影，不持有GPU stage。
use super::super::{
    author_capacity::AuthorCapacities,
    budget::{CreationReceipt, Families},
    SceneProgramDemand,
};
use crate::canvas_wgpu::{scene::SceneRenderer, CanvasRenderError};

/// 本次原stage的栈上计数投影；不是第二份需求、预算或程序所有者。
pub(super) struct StagedProgramCounts {
    pub native_count: u32,
    pub surface_count: u32,
    pub temporal_count: u32,
    pub coating_count: u32,
    pub specular_count: u32,
    pub glass_count: u32,
    pub ao_count: u32,
    pub sheen_count: u32,
    pub main_count: u32,
    pub untextured_count: u32,
    pub wind_count: u32,
    pub wind_surface_count: u32,
    pub wind_reactive_count: u32,
    pub local_count: u32,
    pub author_count: u32,
    pub probe_count: u32,
    pub particle_count: u32,
}

impl SceneRenderer {
    /// 作者计数仍只在原联合admit成功后求值；错误时不提前借stage。
    pub(super) fn admit_staged_programs(
        &mut self,
        demand: SceneProgramDemand,
        prepared: Families,
        legacy: bool,
        counts: StagedProgramCounts,
        dynamic_count: impl FnOnce(&Self) -> u32,
        author_counts: impl FnOnce(&Self) -> [u32; 4],
    ) -> Result<(CreationReceipt, AuthorCapacities, bool), CanvasRenderError> {
        let StagedProgramCounts {
            native_count,
            surface_count,
            temporal_count,
            coating_count,
            specular_count,
            glass_count,
            ao_count,
            sheen_count,
            main_count,
            untextured_count,
            wind_count,
            wind_surface_count,
            wind_reactive_count,
            local_count,
            author_count,
            probe_count,
            particle_count,
        } = counts;
        let requested = self.requested_program_families(
            demand,
            surface_count,
            temporal_count,
            coating_count
                + specular_count
                + glass_count
                + ao_count
                + sheen_count
                + main_count
                + wind_count
                + wind_surface_count
                + wind_reactive_count
                + local_count
                + author_count
                + probe_count
                + particle_count
                + native_count
                + dynamic_count(self),
        );
        let with_untextured = requested.with_coating_pipelines(untextured_count);
        let untextured = super::super::budget::ProgramBudget::fits(
            prepared,
            with_untextured,
            legacy,
            self.config.scene_optional_pipeline_limit,
        );
        let receipt = self.program_budget.admit(
            prepared,
            if untextured {
                with_untextured
            } else {
                requested
            },
            legacy,
            self.config.scene_optional_pipeline_limit,
        )?;
        let [surface_author, dynamic_author, wind_surface_author, wind_reactive_author] =
            author_counts(self);
        let wind_author_counts = [wind_surface_author, wind_reactive_author];
        let author_total =
            author_count + surface_author + dynamic_author + wind_author_counts.iter().sum::<u32>();
        let other_after = prepared
            .pipelines(legacy)
            .checked_sub(self.pipelines.author_programs.counter.live())
            .and_then(|n| n.checked_add(receipt.pipelines.checked_sub(author_total + probe_count)?))
            .expect("原联合程序准入包含且仅包含各个实际作者PSO一次");
        let caps = AuthorCapacities::reserve(
            self,
            other_after,
            [
                author_count,
                probe_count,
                surface_author,
                dynamic_author,
                wind_author_counts[0],
                wind_author_counts[1],
            ],
        )?;
        Ok((receipt, caps, untextured))
    }
}
