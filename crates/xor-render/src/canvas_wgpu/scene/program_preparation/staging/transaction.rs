//! 编译发生在最终身份与Copy提交前；稳定帧不新建Scope或GPU程序。
use super::super::{checked_async, SceneProgramDemand, SceneProgramPlan};
use super::admission::StagedProgramCounts;
use crate::canvas_wgpu::scene as parent_scene;
use crate::canvas_wgpu::CanvasRenderError;
use parent_scene::{shadow_casters::CasterProgram, SceneRenderer};
use std::sync::Arc;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) async fn stage_scene_programs(
        &mut self,
        device: &wgpu::Device,
        demand: SceneProgramDemand,
        author: parent_scene::material_programs::AuthorSceneDemand,
    ) -> Result<SceneProgramPlan, CanvasRenderError> {
        parent_scene::surface_outputs::validate_native_outputs(
            demand.authored_lines,
            demand.auxiliary_outputs,
            demand.temporal_aa,
        )?;
        let mut required = self.stage_required_programs(&demand)?;
        let feedback = demand.visual_feedback && self.pipelines.feedback_face.is_none();
        let native_lines = demand.authored_lines && self.pipelines.authored_lines.is_none();
        let contour_slots = self
            .pipelines
            .contours
            .missing(demand.main_layers.contour_slots());
        let contour_count =
            parent_scene::pipeline::contours::count(contour_slots, self.legacy_programs());
        let wind_stage = self.pipelines.stage_wind(device, demand.wind)?;
        let wind_count = wind_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let probe_stage = self
            .environment
            .stage_probe_cook_programs(demand.reflection_probe_cook);
        let probe_count = probe_stage.as_ref().map_or(0, |p| p.pipeline_count());
        let author_stage = self.pipelines.stage_author_programs(
            device,
            author.clone(),
            self.author_shadow_demand(demand),
        )?;
        let author_count = author_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let (local_stage, local_count) = self.stage_local_shadow_programs(demand);
        let mut main_stage = self
            .pipelines
            .stage_main_layers(device, demand.main_layers)?;
        let main_count = main_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let untextured_count = main_stage.as_ref().map_or(0, |s| s.untextured_count());
        let sheen_stage = self
            .environment
            .stage_sheen_programs_for_demand(demand.sheen);
        let sheen_count = sheen_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let ao_stage = self.screen_ao.stage_programs(demand.screen_ao)?;
        let ao_count = ao_stage.as_ref().map_or(0, |stage| stage.pipeline_count());
        let wind_surface = self.surface_outputs.stage_wind_surface(
            device,
            &self.pipelines,
            demand.auxiliary_outputs,
            demand.temporal_aa,
            demand.wind.active,
            demand.dynamic_surface,
            &author,
        )?;
        let wind_surface_count = wind_surface.as_ref().map_or(0, |s| s.pipeline_count());
        let wind_reactive = self.temporal_reactive.stage_wind_programs(
            device,
            &self.pipelines,
            demand.wind.active && demand.temporal_aa,
        )?;
        let wind_reactive_count = wind_reactive.as_ref().map_or(0, |s| s.pipeline_count());
        let skinning = demand.skinning && self.skinning.program.is_none();
        let skin_surface = self.surface_outputs.stage_dynamic_surface_author(
            device,
            &self.pipelines,
            demand.auxiliary_outputs,
            demand.temporal_aa,
            demand.dynamic_surface,
            &author,
        )?;
        let light_directory =
            demand.light_directory && self.local_lighting.directory_program.is_none();
        let transparent = demand.transparent && self.pipelines.transparent.is_none();
        let terrain = demand.terrain && self.terrain_programs.is_none();
        let lod = demand.lod && self.lod_pipelines.is_none();
        let occlusion = demand.occlusion && !self.occlusion.has_program();
        let occlusion_queries =
            demand.occlusion_queries > 0 && self.occlusion_consumer.program.is_none();
        let casters = demand.casters && self.caster_program.is_none();
        let temporal = demand.temporal_capture && !self.temporal_capture_prepared();
        let count_new = demand.count
            && self
                .draw_count_program_cache
                .as_ref()
                .is_some_and(|cache| !cache.is_prepared());
        let surface_stage = self.surface_outputs.stage_programs_author(
            device,
            &self.pipelines,
            demand.auxiliary_outputs,
            demand.temporal_aa,
            &author,
            demand.authored_lines,
        )?;
        let surface_count = surface_stage
            .as_ref()
            .map_or(0, |stage| stage.pipeline_count());
        let aa_stage =
            self.temporal_aa
                .stage_programs(device, &self.pipelines, demand.temporal_aa)?;
        let reactive_stage =
            self.temporal_reactive
                .stage_programs(device, &self.pipelines, demand.temporal_aa)?;
        let temporal_count = aa_stage.as_ref().map_or(0, |stage| stage.pipeline_count())
            + reactive_stage
                .as_ref()
                .map_or(0, |stage| stage.pipeline_count());
        let coating_stage =
            self.pipelines
                .stage_coating(device, demand.coating, demand.coating_blend)?;
        let specular_stage = self.pipelines.stage_specular(device, demand.specular)?;
        let specular_count = specular_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let coating_count = coating_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let glass_stage = self.pipelines.stage_glass(device, demand.glass)?;
        let background_stage = self.stage_glass_background(device, demand.glass_background)?;
        let glass_count = glass_stage.as_ref().map_or(0, |v| v.pipeline_count())
            + background_stage.as_ref().map_or(0, |v| v.pipeline_count());
        let particle_stage = self
            .particles
            .stage_programs(demand.particles, self.config.scene_msaa.sample_count());
        let precip = demand.precipitation && self.pipelines.precipitation.is_none();
        let precip_coverage = demand.precipitation
            && demand.temporal_aa
            && self.pipelines.precipitation_coverage.is_none();
        let moon = demand.moon && self.pipelines.moon.is_none();
        let particle_count = particle_stage.as_ref().map_or(0, |s| s.pipeline_count());
        let prepared = self.prepared_program_families();
        let legacy = self.legacy_programs();
        let (receipt, caps, untextured) = self.admit_staged_programs(
            demand,
            prepared,
            legacy,
            StagedProgramCounts {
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
                particle_count: particle_count + u32::from(precip) + u32::from(precip_coverage),
                native_count: u32::from(native_lines) + u32::from(feedback) + contour_count,
            },
            |this| {
                skin_surface
                    .as_ref()
                    .map_or(0, |s| s.pipeline_count(&this.pipelines))
                    .saturating_sub(this.surface_outputs.dynamic_requested_count(
                        demand.auxiliary_outputs,
                        demand.temporal_aa,
                        demand.dynamic_surface,
                        this.pipelines.visible.is_some(),
                    ))
            },
            |this| {
                let surface_author = surface_stage
                    .as_ref()
                    .map_or(0, |s| s.author_pipeline_count(&this.pipelines));
                let dynamic_author = skin_surface
                    .as_ref()
                    .map_or(0, |s| s.author_pipeline_count(&this.pipelines));
                let wind_author_counts =
                    wind_surface.as_ref().map_or([0; 2], |s| s.author_counts());
                [
                    surface_author,
                    dynamic_author,
                    wind_author_counts[0],
                    wind_author_counts[1],
                ]
            },
        )?;
        if let Some(stage) = &mut main_stage {
            stage.admit_untextured(untextured);
        }
        main_stage = main_stage.filter(|stage| stage.pipeline_count() != 0);
        let author_capacity = caps.main;
        let probe_capacity = caps.probe;
        let surface_stage = surface_stage.map(|s| s.with_author_capacity(caps.surface));
        let skin_surface = skin_surface.map(|s| s.with_author_capacity(caps.dynamic));
        let wind_surface = wind_surface.map(|s| s.with_capacities(caps.wind));
        let optional_pending = !(!moon
            && !feedback
            && contour_slots == 0
            && !native_lines
            && wind_stage.is_none()
            && wind_surface.is_none()
            && wind_reactive.is_none()
            && particle_stage.is_none()
            && !precip
            && !precip_coverage
            && probe_stage.is_none()
            && author_stage.is_none()
            && local_stage.is_none()
            && main_stage.is_none()
            && sheen_stage.is_none()
            && ao_stage.is_none()
            && !skinning
            && skin_surface.is_none()
            && !light_directory
            && !transparent
            && !lod
            && !terrain
            && !occlusion
            && !occlusion_queries
            && !casters
            && !count_new
            && !temporal
            && glass_stage.is_none()
            && background_stage.is_none()
            && specular_stage.is_none()
            && coating_stage.is_none()
            && surface_stage.is_none()
            && aa_stage.is_none()
            && reactive_stage.is_none());
        if !optional_pending && required.is_empty() {
            let mut plan = SceneProgramPlan::empty();
            // 复用只克隆Arc并把本帧测试创建耗时归零，不能沿用历史冷值。
            plan.count = demand.count.then(|| self.stage_count_program());
            return Ok(plan);
        }
        #[cfg(test)]
        let fault = std::mem::take(&mut self.test_fail_program_preparation);
        let started = web_time::Instant::now();
        let candidate = checked_async(device, "scene future fixed programs", || {
            #[cfg(test)]
            super::super::compilation::inject_validation_fault(device, fault);
            let casters = casters.then(|| {
                Arc::new(CasterProgram::new(
                    device,
                    &self.pipelines,
                    self.indirect_index_mode,
                ))
            });
            let local_stage = local_stage.map(|stage| {
                if let Some(shared) = casters.as_ref() {
                    stage.with_shared_caster(shared)
                } else {
                    stage
                }
            });
            let count = demand.count.then(|| self.stage_count_program());
            let local_shadows = local_stage.map(|stage| stage.prepare(device, &self.pipelines));
            let local_raster = local_shadows
                .as_ref()
                .map(|p| p.raster_layout())
                .or_else(|| self.local_shadows.raster_layout());
            let author = author_stage
                .map(|s| s.prepare(device, &self.pipelines, author_capacity, local_raster))
                .transpose()?;
            let (required, main_layers) =
                super::pair::prepare(device, &self.pipelines, &mut required, main_stage)?;
            Ok::<SceneProgramPlan, CanvasRenderError>(SceneProgramPlan {
                feedback_face: feedback
                    .then(|| parent_scene::pipeline::feedback::create(device, &self.pipelines)),
                authored_lines: native_lines
                    .then(|| parent_scene::pipeline::native_lines::create(device, &self.pipelines)),
                contours: (contour_slots != 0).then(|| {
                    self.pipelines
                        .contours
                        .prepare(device, &self.pipelines, contour_slots)
                }),
                required,
                wind: wind_stage.map(|s| s.prepare(device, &self.pipelines)),
                wind_surface: wind_surface
                    .map(|s| s.prepare(device, &self.pipelines))
                    .transpose()?,
                wind_reactive: wind_reactive.map(|s| s.prepare(device, &self.pipelines)),
                probe_cook: probe_stage
                    .map(|s| s.prepare(device, probe_capacity.expect("六程序数量先获准"))),
                author,
                main_layers,
                local_shadows,
                sheen: sheen_stage.map(|stage| stage.prepare(device)),
                screen_ao: ao_stage.map(|stage| stage.prepare(device)),
                particles: particle_stage.map(|s| s.prepare(device)),
                moon: moon.then(|| self.pipelines.create_moon_program(device)),
                precipitation: precip.then(|| self.pipelines.create_precipitation(device, false)),
                precipitation_coverage: precip_coverage
                    .then(|| self.pipelines.create_precipitation(device, true)),
                skinning: skinning.then(|| parent_scene::skinning::SkinningProgram::new(device)),
                skin_surface: skin_surface
                    .map(|s| s.prepare(device, &self.pipelines))
                    .transpose()?,
                temporal_capture: if temporal {
                    self.stage_temporal_capture_program(device)?
                } else {
                    None
                },
                receipt: Default::default(),
                glass: glass_stage.map(|v| v.prepare(device, &self.pipelines)),
                glass_background: background_stage.map(|v| v.prepare(device)),
                light_directory: light_directory
                    .then(|| Arc::new(parent_scene::light_clusters::DirectoryProgram::new(device))),
                specular: specular_stage.map(|s| s.prepare(device, &self.pipelines)),
                coating: coating_stage.map(|s| s.prepare(device, &self.pipelines)),
                transparent: self.pipelines.stage_transparency(device, transparent),
                lod: self.stage_lod_program(device, lod),
                terrain: terrain
                    .then(|| Arc::new(parent_scene::terrain::TerrainPrograms::new(device))),
                occlusion: self.stage_occlusion_program(device, occlusion),
                occlusion_queries: occlusion_queries.then(|| {
                    Arc::new(parent_scene::occlusion_consumer::OcclusionQueryPrograms::new(device))
                }),
                casters,
                count,
                surface_outputs: surface_stage
                    .map(|stage| stage.prepare(device, &self.pipelines))
                    .transpose()?,
                temporal_aa: aa_stage.map(|stage| stage.prepare(device, &self.pipelines)),
                temporal_reactive: reactive_stage
                    .map(|stage| stage.prepare(device, &self.pipelines)),
            })
        })
        .await
        .and_then(|candidate| candidate);
        self.finish_staged_programs(started, candidate, receipt, optional_pending, &required)
    }
}
