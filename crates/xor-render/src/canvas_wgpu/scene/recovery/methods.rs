//! 恢复需求与联合图扩展；只借同一未来计划。
use super::*;
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn author_program_demand(
        &self,
        views: &FrameViewsPlan,
    ) -> super::super::material_programs::AuthorSceneDemand {
        super::super::material_programs::AuthorSceneDemand::from_mesh(
            self.scene.mesh(),
            views,
            self.main_layers,
        )
    }
    /// 取消恢复也由同次未来消费者决定程序；旧资源仍收费，不沿取消目录猜需求。
    pub(in crate::canvas_wgpu) fn program_demand(&self) -> super::super::SceneProgramDemand {
        super::super::SceneProgramDemand {
            visual_feedback: self.targets.has_renderable_views()
                && self.scene.mesh().batches.iter().any(|b| {
                    b.draw_domain == super::super::mesh::SceneDrawDomain::VisualFeedback
                        && !b.indices.is_empty()
                }),
            authored_lines: self.targets.has_renderable_views()
                && self.scene.mesh().has_authored_lines,
            required_visible_surface: false,
            wind: Default::default(),
            particles: false,
            moon: false,
            precipitation: false,
            local_shadows: self.local_shadows.needs_program(),
            directional_shadows: false,
            screen_ao: self.screen_ao.needs_program(),
            sheen: self.sheen.needs_program(),
            reflection_probe_cook: self.probes.needs_cook_program(),
            main_layers: self.main_layers,
            skinning: false,
            dynamic_surface: false,
            glass: self.glass.demand(self.scene.mesh()),
            glass_background: self.glass.graph_layout().enabled(),
            light_directory: self.targets.has_renderable_views() && self.lights.needs_program(),
            specular: self
                .scene
                .mesh()
                .specular_demand
                .gated(self.targets.has_renderable_views()),
            coating: self.targets.has_renderable_views() && self.scene.mesh().has_coated_surfaces,
            coating_blend: self.targets.has_renderable_views()
                && self.scene.mesh().has_coated_blend,
            temporal_capture: false,
            temporal_aa: false,
            transparent: self.targets.has_renderable_views()
                && !self.scene.mesh().transparent.is_empty(),
            lod: self.lod.needs_program(),
            terrain: self.lod.needs_terrain_program(),
            occlusion: self.occlusion.needs_program(),
            occlusion_queries: self.occlusion.consumer.needed_pipelines(),
            casters: self.casters.needs_program(),
            count: self.draw_count.needs_program(),
            auxiliary_outputs: self.surface_outputs.outputs(),
        }
    }
    /// 可选PSO不足时先退还未创建候选，再在同一原预算下规划完整XY∩Z。
    pub(in crate::canvas_wgpu) fn select_light_directory(
        mut self,
        renderer: &super::super::SceneRenderer,
        device: &wgpu::Device,
        inputs: RecoveryInputs<'_>,
        allowed: bool,
    ) -> Result<Self, CanvasRenderError> {
        if self.lights.needs_program() && !allowed {
            drop(self.lights);
            self.lights = renderer.plan_light_frame_with_policy(
                device,
                inputs.scene,
                inputs.views,
                super::super::local_lighting::LightPlanningBase::AuthoritativeRebuild,
                false,
            )?;
        }
        Ok(self)
    }
    /// 同次恢复未来来源仍归原Scene资源域，只借用Temporal计划所需的窄接口。
    pub(in crate::canvas_wgpu) fn temporal_scene(&self) -> &SceneResourcePlan {
        &self.scene
    }

    /// 所有新Temporal资源必须在scope/业务提交前加入原联合图。
    pub(in crate::canvas_wgpu) fn extend_temporal_graph(
        &mut self,
        renderer: &super::super::SceneRenderer,
        temporal: &super::super::temporal::SceneTemporalPlan,
    ) -> Result<(), CanvasRenderError> {
        let previous =
            std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        let sources = renderer.plan_temporal_color_sources(&self.targets);
        let graph = renderer.plan_temporal_frame_graph(previous, temporal, sources)?;
        let graph = renderer.plan_local_light_frame_graph(graph, &self.lights)?;
        let graph = renderer.plan_glass_frame_graph(
            graph,
            &self.glass,
            renderer.plan_glass_sources(&self.targets, self.glass.graph_layout().enabled()),
        )?;
        self.graph = renderer.plan_sheen_frame_graph(graph, &self.sheen)?;
        Ok(())
    }
    pub(in crate::canvas_wgpu) fn extend_skinning_graph(
        &mut self,
        renderer: &super::super::SceneRenderer,
        layout: std::sync::Arc<crate::production::SkinningGraphLayout>,
        views: &FrameViewsPlan,
    ) -> Result<(), CanvasRenderError> {
        let graph = std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        let graph = renderer.plan_skinning_frame_graph(graph, layout)?;
        let auxiliary = match &graph {
            super::super::SceneFrameGraphPlan::Replace(g) => g.auxiliary_outputs_layout(),
            _ => renderer.graph.auxiliary_outputs_layout(),
        };
        let ao = renderer.plan_screen_ao_graph_layout(
            &self.screen_ao,
            &self.targets,
            views,
            auxiliary,
        )?;
        let graph = renderer.plan_screen_ao_frame_graph(graph, ao)?;
        let graph = renderer.plan_local_shadow_frame_graph(graph, &self.local_shadows)?;
        self.graph = renderer.plan_terrain_frame_graph(graph, &self.lod)?;
        Ok(())
    }
    pub(in crate::canvas_wgpu) fn extend_weather_graph(
        &mut self,
        r: &super::super::SceneRenderer,
        cloud: &super::super::cloud_volume::CloudPlan,
        shelter: &super::super::shelter::ShelterPlan,
    ) -> Result<(), CanvasRenderError> {
        let graph = std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        self.graph = r.plan_weather_graph(graph, cloud, shelter)?;
        Ok(())
    }
    pub(in crate::canvas_wgpu) fn extend_wind_graph(
        &mut self,
        r: &super::super::SceneRenderer,
        w: &super::super::WindFramePlan,
    ) -> Result<Vec<crate::canvas_wgpu::resource_budget::ResourceLease>, CanvasRenderError> {
        let graph = std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        let (graph, owners) = r.plan_wind_frame_graph(graph, w)?;
        self.graph = graph;
        Ok(owners)
    }
    /// 最后可失败checkpoint；总暂存准入后才分配恢复命名域，避免拒绝消耗身份。
    pub(in crate::canvas_wgpu) fn admit_recovery_scope(&mut self) -> Result<(), CanvasRenderError> {
        let started = web_time::Instant::now();
        self.scene.admit_recovery_scope()?;
        self.scene.preflight_timings_mut().identity_scope_ns = super::super::elapsed_ns(started);
        Ok(())
    }
}
