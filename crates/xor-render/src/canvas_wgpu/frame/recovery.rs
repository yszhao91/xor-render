//! 全取消后使用统一空基线；总暂存和身份准入前不修改旧状态。
use super::SceneFrame;
use crate::canvas_wgpu::{
    scene::{
        elapsed_ns, RecoveryInputs, TargetFramePlan, TemporalColorInputs, TemporalFrameInputs,
    },
    uploads::FrameUploads,
    views::FrameViewsPlan,
    CanvasRenderError, WgpuCanvasTarget,
};
use web_time::Instant;

pub(super) async fn encode(
    frame: &mut SceneFrame<'_>,
    target: &mut WgpuCanvasTarget<'_>,
    uploads: &mut FrameUploads<'_>,
    views: &FrameViewsPlan,
    target_plan: TargetFramePlan,
    post_plan: crate::canvas_wgpu::scene::AuthorPostPlan,
) -> Result<(), CanvasRenderError> {
    let particles = frame.renderer.plan_scene_particles(
        target.device,
        uploads,
        frame.snapshot,
        views,
        frame.simulation_time_seconds,
    )?;
    let has_renderable_views = target_plan.has_renderable_views();
    let named_parameter_replay = uploads.pending_named_parameter_replay();
    let inputs = RecoveryInputs {
        assets: frame.assets,
        scene: frame.snapshot,
        views,
        extent: [target.width, target.height],
        gizmo_mode: frame.gizmo_mode,
        display_style: frame.display_style,
        max_chunk_bytes: uploads.max_chunk_bytes(),
        named_parameter_replay: &named_parameter_replay,
        environment_replay: uploads.environment_replay_snapshot(),
        lightmap_source: frame.lightmap_source,
    };
    let mut recovery = frame
        .renderer
        .plan_scene_recovery(target.device, inputs, target_plan)?;
    let wind_plan = frame
        .renderer
        .plan_recovery_wind(
            target.device,
            uploads,
            recovery.temporal_scene(),
            views,
            frame.simulation_time_seconds,
        )?
        .follow_weather(&frame.snapshot.environment);
    let hlod_plan = recovery.plan_hlod(frame.renderer, target.device, inputs)?;
    let skin_plan =
        frame
            .renderer
            .plan_recovery_skinning(target.device, recovery.temporal_scene(), views)?;
    let skin_graph =
        skin_plan.graph_layout(|slot| recovery.temporal_scene().skin_rest_lease(slot).clone())?;
    let temporal_plan = frame.renderer.plan_recovery_temporal(
        target.device,
        uploads,
        recovery.temporal_scene(),
        TemporalFrameInputs {
            views,
            world: frame.world_frame,
            vertex_storage: frame.temporal_vertex_storage,
            color: TemporalColorInputs {
                cloud: frame.renderer.cloud_history(
                    &frame.snapshot.environment,
                    views,
                    frame.simulation_time_seconds,
                ),
                host_extent: [target.width, target.height],
                shading_changed: true,
            },
        },
    )?;
    let temporal_plan = temporal_plan.with_hlod_cut(&hlod_plan);
    let mut demand = recovery.program_demand();
    demand.directional_shadows = frame
        .renderer
        .author_directional_shadow_required(frame.snapshot, true);
    demand.required_visible_surface = frame.renderer.requires_visible_surface(views);
    demand.wind = recovery.temporal_scene().wind_program_demand(
        frame.renderer,
        views,
        demand.local_shadows,
        frame.display_style,
    );
    demand.skinning = skin_plan.needs_program();
    demand.particles = particles.needs_program();
    demand.moon =
        crate::canvas_wgpu::scene::SceneRenderer::moon_demand(&frame.snapshot.environment, views);
    demand.precipitation = crate::canvas_wgpu::scene::SceneRenderer::precipitation_demand(
        &frame.snapshot.environment,
        views,
    );
    demand.dynamic_surface = skin_plan.dynamic_motion(views.auxiliary_outputs().motion_vectors);
    demand.temporal_capture = temporal_plan.needs_program();
    demand.temporal_aa = views.has_temporal_aa_views();
    let author_demand = recovery.author_program_demand(views);
    let directory_allowed =
        frame
            .renderer
            .select_light_directory_programs(target.device, demand, &author_demand)?;
    recovery = recovery.select_light_directory(
        frame.renderer,
        target.device,
        inputs,
        directory_allowed,
    )?;
    demand.light_directory &= directory_allowed;
    recovery.extend_temporal_graph(frame.renderer, &temporal_plan)?;
    recovery.extend_skinning_graph(frame.renderer, skin_graph, views)?;
    let streaming_budget = super::texture_streaming::budget(
        frame.renderer,
        uploads,
        &[recovery.staging_bytes_total, temporal_plan.staging_bytes()],
        true,
    )?;
    let streaming_plan = frame.renderer.plan_recovery_texture_streaming(
        recovery.temporal_scene(),
        frame.snapshot,
        views,
        streaming_budget,
    )?;
    let replay = uploads.pending_material_texture_replay_graph_writes();
    let streaming_graph_owners =
        recovery.extend_texture_streaming_graph(frame.renderer, &streaming_plan, &replay)?;
    recovery.extend_hlod_graph(frame.renderer, &hlod_plan)?;
    let probe_replay = uploads.pending_reflection_probe_replay_graph_writes();
    let probe_graph_owners =
        recovery.extend_reflection_probe_graph(frame.renderer, &probe_replay)?;
    let replay = uploads.pending_lightmap_replay_graph_writes();
    let lightmap_graph_owners = recovery.extend_lightmap_graph(frame.renderer, &replay)?;
    let wind_graph_owners = recovery.extend_wind_graph(frame.renderer, &wind_plan)?;
    recovery.extend_particle_graph(frame.renderer, &particles)?;
    recovery.extend_author_post_graph(frame.renderer, &post_plan, views)?;
    recovery.extend_weather_graph(frame.renderer, &frame.cloud_volume, &frame.shelter)?;
    let temporal_color_owners = temporal_plan.color_resource_leases();
    let started = Instant::now();
    let required = recovery
        .staging_bytes_total
        .checked_add(temporal_plan.staging_bytes())
        .and_then(|v| v.checked_add(streaming_plan.staging_bytes()))
        .ok_or(CanvasRenderError::UploadBudgetExceeded {
            requested_bytes: u64::MAX,
            reserved_bytes: uploads.reserved(),
            max_bytes: uploads.budget_bytes(),
        })?;
    uploads.prepare(target.device, required)?;
    frame
        .renderer
        .preparation_mut()
        .upload_initial_reserve_replay_cpu_ns = elapsed_ns(started);

    let programs = frame
        .renderer
        .stage_scene_programs(target.device, demand, author_demand)
        .await?;
    frame.ensure_source_available()?;
    #[cfg(test)]
    frame.renderer.test_check_program_final_admission()?;
    recovery.admit_recovery_scope()?;
    frame.renderer.publish_scene_programs(programs);
    frame.renderer.commit_weather_fields(
        target.device,
        std::mem::take(&mut frame.cloud_volume),
        std::mem::take(&mut frame.shelter),
    );
    frame.renderer.begin_upload_timing(target);
    uploads.replay_pending(target.encoder);
    frame.renderer.commit_scene_recovery(
        target.device,
        target.queue,
        target.encoder,
        uploads,
        inputs,
        recovery,
    );
    frame
        .renderer
        .commit_texture_streaming(target.device, target.encoder, uploads, streaming_plan);
    frame.renderer.commit_hlod_frame(target.device, hlod_plan);
    frame.renderer.commit_skinning(target.device, skin_plan);
    frame.renderer.commit_temporal(target.device, temporal_plan);
    frame
        .renderer
        .commit_scene_wind(target.device, wind_plan, has_renderable_views);
    frame
        .renderer
        .commit_scene_particles(target.device, particles, views);
    frame.renderer.commit_author_post(target.device, post_plan);
    if has_renderable_views {
        frame.renderer.commit_wind_graph_owners(wind_graph_owners);
        frame
            .renderer
            .commit_lightmap_graph_owners(lightmap_graph_owners);
        frame
            .renderer
            .commit_reflection_probe_graph_owners(probe_graph_owners);
        frame
            .renderer
            .commit_texture_streaming_graph_owners(streaming_graph_owners);
        frame
            .renderer
            .prepare_surface_motion_bindings(target.device);
        frame.renderer.prepare_temporal_aa_bindings(target.device);
        frame
            .renderer
            .prepare_temporal_reactive_bindings(target.device);
        frame.renderer.prepare_author_post_bindings(target.device);
        frame.renderer.prepare_post_color_bindings(target.device);
        frame
            .renderer
            .commit_temporal_color_graph_owners(temporal_color_owners);
    }
    frame
        .renderer
        .end_upload_timing(target.encoder, uploads, true, has_renderable_views);
    frame.renderer.render_views(
        target,
        uploads,
        views,
        frame.display_style,
        &frame.snapshot.environment,
        frame.simulation_time_seconds,
    );
    *frame.assets_dirty = false;
    *frame.texture_residency_dirty = false;
    *frame.scene_dirty = false;
    *frame.lighting_dirty = false;
    *frame.temporal_shading_dirty = false;
    frame.pending_instances.clear();
    frame.acknowledge_environment(has_renderable_views, true);
    // 环境NoRender的独立flag不由此确认：下一实际帧仍会权威重建。
    uploads.acknowledge_scene_rebuild();
    uploads.finish(target.encoder);
    Ok(())
}
