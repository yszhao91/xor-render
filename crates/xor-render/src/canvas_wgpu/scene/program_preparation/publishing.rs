//! 最后身份检查成功后只发布实际候选，不再创建Scope/PSO。
use super::{super::SceneRenderer, SceneProgramPlan};
impl SceneRenderer {
    /// 仅最后身份checkpoint成功后发布；旧已编码命令仍保留原程序与资源。
    pub(in crate::canvas_wgpu) fn publish_scene_programs(&mut self, plan: SceneProgramPlan) {
        let receipt = plan.receipt;
        if let Some(p) = plan.feedback_face {
            self.pipelines.feedback_face = Some(p);
        }
        if let Some(p) = plan.authored_lines {
            self.pipelines.authored_lines = Some(p);
        }
        if let Some(contours) = plan.contours {
            self.pipelines.contours.publish(contours);
        }
        let required_receipt = self.publish_required_programs(plan.required);
        if let Some(p) = plan.wind_reactive {
            self.temporal_reactive.publish(p);
        }
        self.pipelines.publish_wind(plan.wind);
        if let Some(p) = plan.probe_cook {
            self.environment.publish_probe_cook_programs(p);
        }
        if let Some(candidate) = &plan.author {
            self.surface_outputs
                .retain_author_programs(candidate.directory());
        }
        self.pipelines.author_programs.publish(plan.author);
        self.surface_outputs.publish_wind_surface(plan.wind_surface);
        self.local_shadows.publish_programs(plan.local_shadows);
        self.pipelines.publish_main_layers(plan.main_layers);
        if let Some(programs) = plan.sheen {
            self.environment.publish_sheen_programs(programs);
        }
        if let Some(p) = plan.precipitation {
            self.pipelines.precipitation = Some(p);
        }
        if let Some(p) = plan.precipitation_coverage {
            self.pipelines.precipitation_coverage = Some(p);
        }
        if let Some(moon) = plan.moon {
            self.pipelines.moon = Some(moon);
        }
        if let Some(p) = plan.particles {
            self.particles.publish(p);
        }
        if let Some(program) = plan.screen_ao {
            self.screen_ao.publish(program);
        }
        if let Some(p) = plan.skinning {
            self.skinning.program = Some(p);
        }
        if let Some(p) = plan.skin_surface {
            self.surface_outputs.publish_dynamic_surface(p);
        }
        if let Some(program) = plan.light_directory {
            self.local_lighting.directory_program = Some(program);
        }
        self.publish_temporal_capture_program(plan.temporal_capture);
        if let Some(program) = plan.temporal_aa {
            self.temporal_aa.publish(program);
        }
        if let Some(program) = plan.temporal_reactive {
            self.temporal_reactive.publish(program);
        }
        self.pipelines.publish_transparency(plan.transparent);
        self.pipelines.publish_coating(plan.coating);
        self.pipelines.publish_specular(plan.specular);
        self.pipelines.publish_glass(plan.glass);
        if let Some(p) = plan.glass_background {
            self.glass.program = Some(p);
        }
        self.publish_lod_program(plan.lod);
        if let Some(program) = plan.terrain {
            self.terrain_programs = Some(program);
        }
        self.publish_occlusion_program(plan.occlusion);
        if let Some(program) = plan.occlusion_queries {
            self.occlusion_consumer.program = Some(program);
        }
        if let Some(program) = plan.casters {
            self.caster_program = Some(program);
        }
        if let Some(cache) = plan.count {
            self.draw_count_program_cache = Some(cache);
        }
        if let Some(program) = plan.surface_outputs {
            self.surface_outputs.publish(program);
        }
        self.diagnostics.scene_programs = self.program_budget.snapshot(
            self.prepared_program_families(),
            self.legacy_programs(),
            self.config.scene_optional_pipeline_limit,
            receipt,
        );
        self.snapshot_required_programs(required_receipt);
    }
}
