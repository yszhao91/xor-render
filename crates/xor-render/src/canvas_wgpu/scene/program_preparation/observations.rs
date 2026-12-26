//! 实际已发布族成本只读汇总；不以需求标志冒充已创建程序。
use super::super::SceneRenderer;
use super::{budget::Families, SceneProgramDemand};
impl SceneRenderer {
    pub(super) fn legacy_programs(&self) -> bool {
        self.pipelines.environment_flavor
            == super::super::environment::EnvironmentPipelineFlavor::LegacyModes
    }

    pub(super) fn prepared_program_families(&self) -> Families {
        self.prepared_program_families_with_author_count(
            self.pipelines.author_programs.counter.live(),
        )
    }

    // 诊断的&self入口可并发；作者live由原counter.reserve原子读取，不能先读再减。
    pub(super) fn prepared_program_families_with_author_count(
        &self,
        author_count: u32,
    ) -> Families {
        Families::new(SceneProgramDemand {
            // 只记录实际已发布PSO；成本仍由下方同一实际计数收费一次。
            visual_feedback: self.pipelines.feedback_face.is_some(),
            authored_lines: false,
            required_visible_surface: false,
            wind: Default::default(),
            screen_ao: false,
            particles: false,
            moon: self.pipelines.moon.is_some(),
            precipitation: false,
            local_shadows: false,
            directional_shadows: false,
            sheen: false,
            reflection_probe_cook: false,
            main_layers: Default::default(),
            skinning: self.skinning.program.is_some(),
            dynamic_surface: false,
            transparent: self.pipelines.transparent.is_some(),
            coating: false,
            glass: Default::default(),
            glass_background: false,
            specular: Default::default(),
            light_directory: self.local_lighting.directory_program.is_some(),
            coating_blend: false,
            lod: self.lod_pipelines.is_some(),
            terrain: self.terrain_programs.is_some(),
            occlusion: self.occlusion.has_program(),
            occlusion_queries: self
                .occlusion_consumer
                .program
                .as_ref()
                .map_or(0, |p| p.pipeline_count()),
            casters: self.caster_program.is_some(),
            temporal_capture: self.temporal_capture_prepared(),
            temporal_aa: self.temporal_aa.prepared_pipeline_count() > 0,
            count: self
                .draw_count_program_cache
                .as_ref()
                .is_some_and(|cache| cache.is_prepared()),
            auxiliary_outputs: if self.surface_outputs.prepared_pipeline_count() > 0 {
                crate::canvas::CanvasAuxiliaryOutputs {
                    depth: true,
                    ..Default::default()
                }
            } else {
                Default::default()
            },
        })
        .with_surface_pipelines(self.surface_outputs.prepared_pipeline_count())
        .with_coating_pipelines(
            u32::from(self.pipelines.feedback_face.is_some())
                + self.pipelines.contours.pipeline_count()
                + u32::from(self.pipelines.authored_lines.is_some())
                + author_count
                + self.local_shadows.prepared_pipeline_count()
                + self.pipelines.main_layer_pipeline_count()
                + self.pipelines.wind_pipeline_count()
                + self.environment.sheen_prepared_pipeline_count()
                + self.screen_ao.prepared_pipeline_count()
                + self.particles.prepared_pipeline_count()
                + u32::from(self.pipelines.precipitation.is_some())
                + u32::from(self.pipelines.precipitation_coverage.is_some())
                + self.pipelines.coating_pipeline_count()
                + self.pipelines.specular_pipeline_count()
                + self.pipelines.glass_pipeline_count()
                + self
                    .glass
                    .program
                    .as_ref()
                    .map_or(0, |p| 2 + u32::from(p.reuse.is_some())),
        )
        .with_temporal_pipelines(
            self.temporal_aa.prepared_pipeline_count()
                + self.temporal_reactive.prepared_pipeline_count(),
        )
    }
}
