//! 可选目录与实际未来程序共用同一成本函数；不足不改变作者灯或必须程序门禁。
use super::super::SceneRenderer;
use super::{
    SceneProgramDemand,
    budget::{Families, ProgramBudget},
};
use crate::canvas_wgpu::CanvasRenderError;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn select_light_directory_programs(
        &self,
        device: &wgpu::Device,
        demand: SceneProgramDemand,
        author: &super::super::material_programs::AuthorSceneDemand,
    ) -> Result<bool, CanvasRenderError> {
        if !demand.light_directory {
            return Ok(false);
        }
        if self.local_lighting.directory_program.is_some() {
            return Ok(true);
        }
        // 以下stage只验证能力和返回配方；真正PSO创建仍在联合资源准入之后。
        let surface = self.surface_outputs.stage_programs_author(
            device,
            &self.pipelines,
            demand.auxiliary_outputs,
            demand.temporal_aa,
            author,
            demand.authored_lines,
        )?;
        let author_count = self
            .pipelines
            .stage_author_programs(device, author.clone(), self.author_shadow_demand(demand))?
            .as_ref()
            .map_or(0, |s| s.pipeline_count());
        let dynamic_count = self
            .surface_outputs
            .stage_dynamic_surface_author(
                device,
                &self.pipelines,
                demand.auxiliary_outputs,
                demand.temporal_aa,
                demand.dynamic_surface,
                author,
            )?
            .as_ref()
            .map_or(0, |s| s.pipeline_count(&self.pipelines));
        let dynamic_extra =
            dynamic_count.saturating_sub(self.surface_outputs.dynamic_requested_count(
                demand.auxiliary_outputs,
                demand.temporal_aa,
                demand.dynamic_surface,
                self.pipelines.visible.is_some(),
            ));
        let aa = self
            .temporal_aa
            .stage_programs(device, &self.pipelines, demand.temporal_aa)?;
        let reactive =
            self.temporal_reactive
                .stage_programs(device, &self.pipelines, demand.temporal_aa)?;
        let coat = self
            .pipelines
            .stage_coating(device, demand.coating, demand.coating_blend)?;
        let spec = self.pipelines.stage_specular(device, demand.specular)?;
        let glass = self.pipelines.stage_glass(device, demand.glass)?;
        let background = self.stage_glass_background(device, demand.glass_background)?;
        let requested = self.requested_program_families(
            demand,
            surface.as_ref().map_or(0, |s| s.pipeline_count()),
            aa.as_ref().map_or(0, |s| s.pipeline_count())
                + reactive.as_ref().map_or(0, |s| s.pipeline_count()),
            u32::from(demand.visual_feedback && self.pipelines.feedback_face.is_none())
                + super::super::pipeline::contours::count(
                    self.pipelines
                        .contours
                        .missing(demand.main_layers.contour_slots()),
                    self.legacy_programs(),
                )
                + u32::from(demand.authored_lines && self.pipelines.authored_lines.is_none())
                + author_count
                + self
                    .particles
                    .stage_programs(demand.particles, self.config.scene_msaa.sample_count())
                    .as_ref()
                    .map_or(0, |s| s.pipeline_count())
                + dynamic_extra
                + coat.as_ref().map_or(0, |s| s.pipeline_count())
                + spec.as_ref().map_or(0, |s| s.pipeline_count())
                + glass.as_ref().map_or(0, |v| v.pipeline_count())
                + background.as_ref().map_or(0, |v| v.pipeline_count())
                + self
                    .screen_ao
                    .stage_programs(demand.screen_ao)?
                    .as_ref()
                    .map_or(0, |s| s.pipeline_count())
                + self
                    .pipelines
                    .stage_main_layers(device, demand.main_layers)?
                    .as_ref()
                    .map_or(0, |s| s.pipeline_count())
                + self.stage_local_shadow_programs(demand).1
                + self
                    .environment
                    .stage_sheen_programs_for_demand(demand.sheen)
                    .as_ref()
                    .map_or(0, |s| s.pipeline_count()),
        );
        Ok(ProgramBudget::fits(
            self.prepared_program_families(),
            requested,
            self.legacy_programs(),
            self.config.scene_optional_pipeline_limit,
        ))
    }
    pub(super) fn requested_program_families(
        &self,
        demand: SceneProgramDemand,
        surface: u32,
        temporal: u32,
        coat: u32,
    ) -> Families {
        Families::new(SceneProgramDemand {
            moon: demand.moon && self.pipelines.moon.is_none(),
            skinning: demand.skinning && self.skinning.program.is_none(),
            transparent: demand.transparent && self.pipelines.transparent.is_none(),
            light_directory: demand.light_directory
                && self.local_lighting.directory_program.is_none(),
            lod: demand.lod && self.lod_pipelines.is_none(),
            terrain: demand.terrain && self.terrain_programs.is_none(),
            occlusion: demand.occlusion && !self.occlusion.has_program(),
            occlusion_queries: if self.occlusion_consumer.program.is_some() {
                0
            } else {
                demand.occlusion_queries
            },
            casters: demand.casters && self.caster_program.is_none(),
            count: demand.count
                && self
                    .draw_count_program_cache
                    .as_ref()
                    .is_some_and(|c| !c.is_prepared()),
            temporal_capture: demand.temporal_capture && !self.temporal_capture_prepared(),
            ..Default::default()
        })
        .with_surface_pipelines(
            surface
                + self.surface_outputs.dynamic_requested_count(
                    demand.auxiliary_outputs,
                    demand.temporal_aa,
                    demand.dynamic_surface,
                    self.pipelines.visible.is_some(),
                ),
        )
        .with_temporal_pipelines(temporal)
        .with_coating_pipelines(coat)
    }
}
