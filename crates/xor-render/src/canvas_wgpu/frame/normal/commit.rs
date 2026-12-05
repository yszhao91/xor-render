//! 程序与最终身份成功后，只消费获准计划；不新增reserve或业务Result。
use super::super::SceneFrame;
use crate::canvas_wgpu::{
    scene::*, uploads::FrameUploads, views::FrameViewsPlan, WgpuCanvasTarget,
};

pub(super) struct FrameCommitPlans {
    pub author_post: crate::canvas_wgpu::scene::AuthorPostPlan,
    pub hlod_plan: HlodFramePlan,
    pub wind_plan: WindFramePlan,
    pub wind_graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub particles: ParticleFramePlan,
    pub spatial_maintenance: SpatialMaintenancePlan,
    pub spatial_frame: SpatialFramePlan,
    pub streaming_plan: TextureStreamingPlan,
    pub streaming_graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub lightmap_plan: crate::canvas_wgpu::scene::LightmapFramePlan,
    pub lightmap_graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub texture_plan: Option<super::planning::AssetUpdatePlan>,
    pub scene_plan: SceneUpdatePlan,
    pub scene_planning_cpu_ns: u64,
    pub scope_cpu_ns: u64,
    pub occlusion_plan: SceneOcclusionPlan,
    pub lod_plan: SceneLodPlan,
    pub draw_count_plan: SceneDrawCountPlan,
    pub glass_plan: GlassFramePlan,
    pub light_plan: LightFramePlan,
    pub environment_plan: EnvironmentFramePlan,
    pub sheen_plan: SceneSheenPlan,
    pub probe_plan: EnvironmentProbePlan,
    pub probe_graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub target_plan: TargetFramePlan,
    pub surface_plan: SceneSurfacePlan,
    pub screen_ao: ScreenAoFramePlan,
    pub local_shadows: LocalShadowFramePlan,
    pub local_shadow_owners: (
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ),
    pub skin_plan: SkinningFramePlan,
    pub temporal_plan: SceneTemporalPlan,
    pub shadow_plan: ShadowFamiliesPlan,
    pub shadow_geometry_plan: ShadowGeometryFramePlan,
    pub caster_plan: SceneShadowCasterPlan,
    pub graph_plan: SceneFrameGraphPlan,
    pub temporal_color_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
}

pub(super) fn encode(
    frame: &mut SceneFrame<'_>,
    target: &mut WgpuCanvasTarget<'_>,
    uploads: &mut FrameUploads<'_>,
    views: &FrameViewsPlan,
    plans: FrameCommitPlans,
) {
    let FrameCommitPlans {
        author_post,
        hlod_plan,
        wind_plan,
        wind_graph_owners,
        particles,
        spatial_maintenance,
        spatial_frame,
        streaming_plan,
        streaming_graph_owners,
        texture_plan,
        lightmap_plan,
        lightmap_graph_owners,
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
        probe_graph_owners,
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
        graph_plan,
        temporal_color_owners,
    } = plans;
    let has_renderable_views = target_plan.has_renderable_views();
    frame.renderer.commit_weather_fields(
        target.device,
        std::mem::take(&mut frame.cloud_volume),
        std::mem::take(&mut frame.shelter),
    );
    frame.renderer.begin_upload_timing(target);
    uploads.replay_pending(target.encoder);
    if let Some(plan) = texture_plan {
        super::planning::commit(frame, target, uploads, plan);
    }
    if let Some(plan) = lightmap_plan.gpu {
        frame
            .renderer
            .commit_lightmap_textures(target.device, target.encoder, uploads, plan);
    }
    frame.renderer.publish_lightmap_qualification(
        lightmap_plan.receivers,
        lightmap_plan.source,
        has_renderable_views,
    );
    super::super::resources::commit(
        frame,
        target.device,
        target.encoder,
        uploads,
        scene_plan,
        scene_planning_cpu_ns.saturating_add(scope_cpu_ns),
    );
    frame.renderer.commit_spatial_maintenance(
        target.device,
        target.encoder,
        uploads,
        spatial_maintenance,
    );
    frame
        .renderer
        .commit_spatial_frame(target.device, spatial_frame);
    frame
        .renderer
        .commit_texture_streaming(target.device, target.encoder, uploads, streaming_plan);
    // 实际Scene buffers与材质已交换，producer只消费预先获准的相同未来布局。
    frame
        .renderer
        .commit_scene_occlusion(target.device, occlusion_plan);
    uploads.set_tail_reserve(0);
    frame
        .renderer
        .commit_scene_lod(target.device, target.encoder, uploads, lod_plan);
    frame.renderer.commit_hlod_frame(target.device, hlod_plan);
    frame.renderer.commit_scene_draw_count(draw_count_plan);
    frame.renderer.commit_glass(target.device, glass_plan);
    frame
        .renderer
        .commit_light_frame(target.device, target.encoder, uploads, light_plan);
    frame.renderer.commit_environment_frame(
        target.device,
        target.queue,
        target.encoder,
        uploads,
        environment_plan,
    );
    frame.renderer.commit_scene_sheen(target.device, sheen_plan);
    frame.renderer.commit_scene_reflection_probes(
        target.device,
        target.queue,
        target.encoder,
        uploads,
        probe_plan,
    );
    frame
        .renderer
        .commit_frame_targets(target.device, uploads, target_plan);
    frame
        .renderer
        .commit_surface_outputs(target.device, target.encoder, uploads, surface_plan);
    frame.renderer.prepare_surface_bindings(target.device);
    frame
        .renderer
        .commit_scene_screen_ao(target.device, screen_ao);
    frame.renderer.commit_skinning(target.device, skin_plan);
    frame.renderer.commit_temporal(target.device, temporal_plan);
    frame
        .renderer
        .commit_scene_wind(target.device, wind_plan, has_renderable_views);
    frame
        .renderer
        .commit_scene_particles(target.device, particles, views);
    *frame.temporal_shading_dirty = false;
    frame
        .renderer
        .commit_author_post(target.device, author_post);
    if has_renderable_views {
        frame
            .renderer
            .prepare_surface_motion_bindings(target.device);
        frame.renderer.prepare_temporal_aa_bindings(target.device);
        frame
            .renderer
            .prepare_temporal_reactive_bindings(target.device);
        frame.renderer.prepare_author_post_bindings(target.device);
        frame.renderer.prepare_post_color_bindings(target.device);
    }
    frame
        .renderer
        .commit_shadow_resources(target.device, shadow_plan);
    frame.renderer.commit_shadow_geometry(shadow_geometry_plan);
    frame
        .renderer
        .commit_shadow_casters(target.device, caster_plan);
    frame
        .renderer
        .commit_scene_local_shadows(target.device, local_shadows);
    frame.renderer.commit_frame_graph(graph_plan);
    if has_renderable_views {
        frame.renderer.commit_wind_graph_owners(wind_graph_owners);
    }
    if has_renderable_views {
        frame
            .renderer
            .commit_lightmap_graph_owners(lightmap_graph_owners);
    }
    if has_renderable_views {
        frame
            .renderer
            .commit_reflection_probe_graph_owners(probe_graph_owners);
    }
    if has_renderable_views {
        frame
            .renderer
            .commit_texture_streaming_graph_owners(streaming_graph_owners);
    }
    if has_renderable_views {
        frame
            .renderer
            .commit_local_shadow_graph_owners(local_shadow_owners);
    }
    if has_renderable_views {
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
    frame.acknowledge_environment(has_renderable_views, false);
    // scope后没有业务Result分支；实际取消仍由完成/析构守卫处理。
    uploads.finish(target.encoder);
}
