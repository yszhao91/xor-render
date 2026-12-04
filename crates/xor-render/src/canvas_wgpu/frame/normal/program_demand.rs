//! 同一未来计划的有限程序需求；不是旧installed计数或另一个预算权威。
use crate::canvas_wgpu::{scene::*, views::FrameViewsPlan};
pub(super) struct Inputs<'a> {
    pub particles: bool,
    pub lighting_source: &'a crate::canvas_scene::CanvasSceneSnapshot,
    pub lighting_changed: bool,
    pub scene_plan: &'a SceneUpdatePlan,
    pub probes: &'a EnvironmentProbePlan,
    pub local_shadows: &'a LocalShadowFramePlan,
    pub screen_ao: &'a ScreenAoFramePlan,
    pub sheen_plan: &'a SceneSheenPlan,
    pub skin_plan: &'a SkinningFramePlan,
    pub glass_plan: &'a GlassFramePlan,
    pub temporal_plan: &'a SceneTemporalPlan,
    pub light_plan: &'a LightFramePlan,
    pub lod_plan: &'a SceneLodPlan,
    pub occlusion_plan: &'a SceneOcclusionPlan,
    pub caster_plan: &'a SceneShadowCasterPlan,
    pub draw_count_plan: &'a SceneDrawCountPlan,
}
pub(super) fn demand(
    current: &SceneRenderer,
    views: &FrameViewsPlan,
    inputs: Inputs<'_>,
    style: crate::canvas_scene::CanvasDisplayStyle,
) -> SceneProgramDemand {
    let Inputs {
        particles,
        lighting_source,
        lighting_changed,
        scene_plan,
        probes,
        local_shadows,
        screen_ao,
        sheen_plan,
        skin_plan,
        glass_plan,
        temporal_plan,
        light_plan,
        lod_plan,
        occlusion_plan,
        caster_plan,
        draw_count_plan,
    } = inputs;
    let has_views = views.has_renderable_views();
    let program_demand = SceneProgramDemand {
        visual_feedback: has_views && scene_plan.has_visual_feedback(current),
        authored_lines: has_views && scene_plan.has_authored_lines(current),
        required_visible_surface: current.requires_visible_surface(views),
        wind: scene_plan.wind_program_demand(current, views, local_shadows.needs_program(), style),
        particles,
        moon: SceneRenderer::moon_demand(&lighting_source.environment, views),
        precipitation: SceneRenderer::precipitation_demand(&lighting_source.environment, views),
        local_shadows: local_shadows.needs_program(),
        directional_shadows: current
            .author_directional_shadow_required(lighting_source, lighting_changed),
        screen_ao: screen_ao.needs_program(),
        sheen: sheen_plan.needs_program(),
        reflection_probe_cook: probes.needs_cook_program(),
        main_layers: scene_plan
            .main_layer_demand(
                current,
                views,
                screen_ao.needs_program(),
                probes.enabled(),
                style,
            )
            .with_local_shadows(local_shadows.needs_program()),
        skinning: skin_plan.needs_program(),
        dynamic_surface: skin_plan.dynamic_motion(views.auxiliary_outputs().motion_vectors),
        glass: current.scene_glass_demand(scene_plan, glass_plan),
        glass_background: glass_plan.graph_layout().enabled(),
        temporal_capture: temporal_plan.needs_program(),
        temporal_aa: views.has_temporal_aa_views(),
        transparent: has_views && scene_plan.needs_transparency(current),
        specular: scene_plan.specular_demand(current).gated(has_views),
        coating: has_views && scene_plan.needs_coating(current),
        light_directory: has_views && light_plan.needs_program(),
        coating_blend: has_views && scene_plan.needs_coating_blend(current),
        lod: lod_plan.needs_program(),
        terrain: lod_plan.needs_terrain_program(),
        occlusion: occlusion_plan.needs_program(),
        occlusion_queries: occlusion_plan.query_pipeline_count(),
        casters: caster_plan.needs_program(),
        count: draw_count_plan.needs_program(),
        auxiliary_outputs: views.auxiliary_outputs(),
    };
    program_demand
}
