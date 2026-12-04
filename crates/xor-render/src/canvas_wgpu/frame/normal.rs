//! 常规帧先固定全部域计划与完整暂存；最后身份准入后仅消费获准结果。
mod admission;
mod commit;
mod environment;
mod graph;
mod hlod;
mod particle_plan;
mod planning;
mod program_demand;
mod programs;
mod spatial;
mod surface_plans;
mod temporal;
mod wind;
use super::SceneFrame;
use crate::canvas_wgpu::{
    scene::{LodFrameInputs, OcclusionFrameInputs, TargetFramePlan},
    uploads::FrameUploads,
    views::FrameViewsPlan,
    CanvasRenderError, WgpuCanvasTarget,
};
pub(super) async fn encode(
    frame: &mut SceneFrame<'_>,
    target: &mut WgpuCanvasTarget<'_>,
    uploads: &mut FrameUploads<'_>,
    views: &FrameViewsPlan,
    target_plan: TargetFramePlan,
    post_plan: crate::canvas_wgpu::scene::AuthorPostPlan,
) -> Result<(), CanvasRenderError> {
    frame.renderer.validate_lod_config()?;
    let particles = particle_plan::plan(frame, target.device, uploads, views)?;
    let shadow_plan = frame.renderer.plan_shadow_resources(target.device, views)?;
    let has_renderable_views = target_plan.has_renderable_views();
    let environment_plan = environment::global(frame, uploads, has_renderable_views)?;
    let (texture_plan, mut scene_plan, scene_planning_cpu_ns, lightmap_plan) =
        planning::plan(frame, target.device, uploads.max_chunk_bytes(), views)?;
    let wind_plan = wind::plan(frame, target.device, uploads, &scene_plan, views)?;
    let sheen_plan = frame
        .renderer
        .plan_scene_sheen(&scene_plan, &environment_plan, views)?;
    let probe_plan = environment::probes(frame, uploads, views, &environment_plan, &sheen_plan)?;
    // 完整快照的纯层变化只更新Meta；不能仅因Full标记重新提取灯表。
    let refresh_lighting =
        scene_plan.updates_lighting() || *frame.lighting_dirty || *frame.assets_dirty;
    let mut light_plan =
        frame
            .renderer
            .plan_light_frame(target.device, frame.snapshot, views, refresh_lighting)?;
    let local_shadows = frame.renderer.plan_scene_local_shadows(
        target.device,
        &scene_plan,
        frame.snapshot,
        views,
        refresh_lighting,
    )?;
    let lod_plan =
        frame
            .renderer
            .plan_scene_lod(target.device, &scene_plan, LodFrameInputs { views })?;
    let hlod_plan = hlod::plan(
        frame,
        target.device,
        &scene_plan,
        &lod_plan,
        views,
        texture_plan.as_ref(),
    )?;
    let occlusion_plan = frame.renderer.plan_scene_occlusion(
        target.device,
        &scene_plan,
        OcclusionFrameInputs {
            views,
            extent: [target.width, target.height],
            display_style: frame.display_style,
            lod: &lod_plan,
        },
    )?;
    let surface_plans::SurfacePlans {
        caster_plan,
        draw_count_plan,
        shadow_geometry_plan,
        spatial_maintenance,
        spatial_frame,
    } = surface_plans::plan(
        frame,
        target.device,
        &scene_plan,
        &lod_plan,
        views,
        &shadow_plan,
        refresh_lighting,
    )?;
    let material_graph = graph::material_layout(frame.renderer, &scene_plan, texture_plan.as_ref());
    let material_graph =
        material_graph.with_named_parameter_replay(uploads.pending_named_parameter_replay());
    let surface_plan = frame.renderer.plan_scene_surface_outputs(
        target.device,
        &scene_plan,
        frame.snapshot,
        views,
    )?;
    let screen_ao = frame.renderer.plan_scene_screen_ao(target.device, views)?;
    let skin_plan = frame
        .renderer
        .plan_scene_skinning(target.device, &scene_plan, views)?;
    let shading_changed = lightmap_plan.receivers.is_some()
        || *frame.temporal_shading_dirty
        || texture_plan.is_some()
        || *frame.environment_source_dirty
        || *frame.environment_params_dirty
        || scene_plan.shading_changed();
    let temporal_plan =
        temporal::plan(frame, target, uploads, &scene_plan, views, shading_changed)?;
    let temporal_plan = temporal_plan.with_hlod_cut(&hlod_plan);
    let glass_plan = frame
        .renderer
        .plan_scene_glass(target.device, &scene_plan, views)?;
    let mut program_demand = program_demand::demand(
        frame.renderer,
        views,
        program_demand::Inputs {
            particles: particles.needs_program(),
            lighting_source: frame.snapshot,
            lighting_changed: refresh_lighting,
            scene_plan: &scene_plan,
            probes: &probe_plan,
            local_shadows: &local_shadows,
            screen_ao: &screen_ao,
            sheen_plan: &sheen_plan,
            skin_plan: &skin_plan,
            glass_plan: &glass_plan,
            temporal_plan: &temporal_plan,
            light_plan: &light_plan,
            lod_plan: &lod_plan,
            occlusion_plan: &occlusion_plan,
            caster_plan: &caster_plan,
            draw_count_plan: &draw_count_plan,
        },
        frame.display_style,
    );
    let author_demand =
        scene_plan.author_program_demand(frame.renderer, views, program_demand.main_layers);
    light_plan = light_plan.select_current_programs(
        frame.renderer,
        target.device,
        frame.snapshot,
        views,
        refresh_lighting,
        (&mut program_demand, &author_demand),
    )?;
    let graph_plan = graph::prepare(
        frame.renderer,
        views,
        graph::GraphInputs {
            scene: &scene_plan,
            environment: &environment_plan,
            occlusion: &occlusion_plan,
            lod: &lod_plan,
            shadows: &shadow_plan,
            casters: &caster_plan,
            materials: &material_graph,
            draw_count: &draw_count_plan,
            targets: &target_plan,
            surface: &surface_plan,
            temporal: &temporal_plan,
            light: &light_plan,
            glass: &glass_plan,
            sheen: &sheen_plan,
            skin: &skin_plan,
            ao: &screen_ao,
            local_shadows: &local_shadows,
        },
    )?;
    let streaming_budget = super::texture_streaming::budget(
        frame.renderer,
        uploads,
        &[
            frame.renderer.frame_uniform_staging_bytes(views),
            scene_plan.staging_bytes(),
            lightmap_plan.staging_bytes(),
            texture_plan.as_ref().map_or(0, |p| p.staging_bytes()),
            light_plan.staging_bytes,
            environment_plan.staging_bytes,
            probe_plan.staging_bytes,
            lod_plan.staging_bytes,
            caster_plan.staging_bytes(),
            shadow_geometry_plan.staging_bytes(),
            surface_plan.staging_bytes(),
            screen_ao.staging_bytes(views),
            local_shadows.staging_bytes(),
            temporal_plan.staging_bytes(),
            spatial_maintenance.staging_bytes(),
        ],
        texture_plan.is_some(),
    )?;
    let streaming_plan = frame.renderer.plan_texture_streaming(
        &scene_plan,
        frame.snapshot,
        views,
        streaming_budget,
    )?;
    let finished_graph = graph::finish(
        frame.renderer,
        uploads,
        graph_plan,
        graph::FinalInputs {
            streaming: &streaming_plan,
            occlusion: &occlusion_plan,
            spatial: &spatial_frame,
            hlod: &hlod_plan,
            probes: &probe_plan,
            environment: &environment_plan,
            lightmaps: lightmap_plan.gpu.as_ref(),
            wind: &wind_plan,
            cloud: &frame.cloud_volume,
            shelter: &frame.shelter,
        },
    )?;
    let particle_graph = frame
        .renderer
        .plan_particle_frame_graph(finished_graph.graph, &particles)?;
    let final_graph = frame
        .renderer
        .plan_author_post_graph(particle_graph, &post_plan, views)?;
    let local_shadow_owners = frame
        .renderer
        .plan_local_shadow_graph_owners(&local_shadows);
    let temporal_color_owners = temporal_plan.color_resource_leases();
    let admitted = admission::prepare(
        target.device,
        uploads,
        &mut scene_plan,
        frame.renderer.frame_uniform_staging_bytes(views),
        texture_plan.as_ref().map_or(0, |plan| plan.staging_bytes()),
        [
            streaming_plan.staging_bytes(),
            lightmap_plan.staging_bytes(),
            light_plan.staging_bytes,
            environment_plan.staging_bytes,
            probe_plan.staging_bytes,
            lod_plan.staging_bytes,
            caster_plan.staging_bytes(),
            shadow_geometry_plan.staging_bytes(),
            surface_plan.staging_bytes(),
            screen_ao.staging_bytes(views),
            local_shadows.staging_bytes(),
            temporal_plan.staging_bytes(),
            spatial_maintenance.staging_bytes(),
        ],
    )?;
    let scope_cpu_ns = programs::prepare_and_publish(
        frame,
        target.device,
        &mut scene_plan,
        program_demand,
        author_demand,
    )
    .await?;
    admission::publish_timings(frame, admitted);
    commit::encode(
        frame,
        target,
        uploads,
        views,
        commit::FrameCommitPlans {
            author_post: post_plan,
            hlod_plan,
            wind_plan,
            wind_graph_owners: finished_graph.wind_owners,
            spatial_maintenance,
            spatial_frame,
            streaming_plan,
            streaming_graph_owners: finished_graph.streaming_owners,
            texture_plan,
            lightmap_plan,
            lightmap_graph_owners: finished_graph.lightmap_owners,
            scene_plan,
            scene_planning_cpu_ns,
            scope_cpu_ns,
            occlusion_plan,
            lod_plan,
            draw_count_plan,
            glass_plan,
            light_plan,
            environment_plan,
            sheen_plan,
            probe_plan,
            probe_graph_owners: finished_graph.probe_owners,
            target_plan,
            surface_plan,
            screen_ao,
            local_shadows,
            local_shadow_owners,
            skin_plan,
            temporal_plan,
            shadow_plan,
            shadow_geometry_plan,
            caster_plan,
            graph_plan: final_graph,
            particles,
            temporal_color_owners,
        },
    );
    Ok(())
}
