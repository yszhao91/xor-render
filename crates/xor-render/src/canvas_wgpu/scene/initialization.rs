//! 共享设备上的生产管线与场景资源装配。
use super::{
    resources, PostProcessor, PrimitiveMeshes, SceneLighting, SceneMesh, ScenePipelines,
    SceneRenderer, SceneResourceUpdateStats, MAX_VIEWPORTS,
};
use crate::canvas_wgpu::initialization::timing::CreationTiming;
use crate::production::ProductionRendererConfig;
use std::collections::HashMap;
mod degradations;
mod initial_diagnostics;
mod resource_seed;
mod shader_target;
mod uniform_seed;
mod validation;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        output_sample_count: u32,
        config: ProductionRendererConfig,
        multi_draw_authorized: bool,
        cpu_profile: Option<&super::cpu_preparation::SceneCpuProfile>,
        timing: &mut CreationTiming,
    ) -> Result<Self, crate::canvas_wgpu::CanvasRenderError> {
        let started = timing.start();
        Self::validate_spatial_maintenance(config)?;
        Self::validate_specular_aa(config)?;
        Self::validate_texture_streaming(config)?;
        let config = config.sanitized();
        Self::validate_specular_aa(config)?;
        Self::validate_texture_streaming(config)?;
        config.shadow_cascades.validate().map_err(|error| {
            crate::canvas_wgpu::CanvasRenderError::InvalidShadowCascades {
                field: error.field,
                reason: error.reason,
            }
        })?;
        let environment_capabilities =
            super::environment::EnvironmentCapabilities::new(device.limits(), device.features())
                .with_hdr_enabled(config.gpu_environment_ibl)
                .with_material_sampling(super::instance_binding::storage_instances(device))
                .with_normal_statistics(
                    config.specular_aa == crate::production::SpecularAaMode::GeometricAndTexture,
                );
        ScenePipelines::validate_normal_moment_limits(
            device,
            &config,
            environment_capabilities.flavor(),
        )?;
        super::terrain::surface_normals::limits::validate_device(
            device,
            &config,
            environment_capabilities.flavor(),
        )?;
        ScenePipelines::validate_shadow_cascade_limits(
            device,
            &config,
            environment_capabilities.flavor(),
        )?;
        Self::validate_scene_table_seed(device, config)?;
        let seed = uniform_seed::UniformSeed::plan(&device.limits(), config.target_budget_bytes)?;
        let visibility_enabled = config.gpu_visibility && super::visibility::supported(device);
        let multi_draw_enabled =
            config.gpu_multi_draw && multi_draw_authorized && visibility_enabled;
        let indirect_index_mode = if multi_draw_enabled {
            super::visibility::IndirectIndexMode::GlobalFirstInstance
        } else {
            super::visibility::IndirectIndexMode::PerDrawBase
        };
        let lod_enabled = config.gpu_mesh_lod
            && visibility_enabled
            && super::visibility::lod::LodCapabilities::new(device).supported();
        let spatial_enabled = visibility_enabled
            && !lod_enabled
            && config.gpu_spatial_visibility
            && device.limits().max_storage_buffers_per_shader_stage >= 8
            && device.limits().max_bindings_per_bind_group >= 10;
        CreationTiming::factory_branch(
            Some(&mut *timing),
            "visibility",
            visibility_enabled && !lod_enabled,
        );
        CreationTiming::factory_branch(Some(&mut *timing), "hierarchy", spatial_enabled);
        let pipeline_started = timing.start();
        let pipelines =
            ScenePipelines::new(device, config, environment_capabilities.flavor(), timing);
        timing.record("scene_pipelines", pipeline_started);
        let resource_seed::SceneResources {
            environment,
            view_uniforms,
            instance_buffers,
            uniform_bind_group,
            graph,
            local_lights_enabled,
            gpu_timer,
            upload_gpu_timer,
            gpu_timestamps,
            shadow_sampler,
        } = resource_seed::SceneResources::create(
            device,
            config,
            &pipelines,
            environment_capabilities,
            seed.layout,
            seed.scene,
            [visibility_enabled, lod_enabled, spatial_enabled],
            timing,
        );
        // caster共享这个原账本；LOD模式也不能另开同额度的第二账户。
        let visibility_budget = crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
            config.visibility_budget_bytes,
            0,
        )
        .0;
        let visibility = timing.measure("visibility", |timing| {
            if visibility_enabled && !lod_enabled {
                super::visibility::GpuVisibility::new_with_budget(
                    device,
                    visibility_budget.clone(),
                    spatial_enabled,
                    indirect_index_mode,
                    Some(&mut *timing),
                )
                .map(Some)
            } else {
                Ok(None)
            }
        })?;
        let degradations = degradations::messages(
            config,
            gpu_timestamps,
            visibility_enabled,
            spatial_enabled,
            lod_enabled,
            multi_draw_enabled,
        );
        let renderer = Self {
            program_budget: Default::default(),
            skinning: Default::default(),
            wind: Default::default(),
            particles: Default::default(),
            occlusion: super::occlusion::OcclusionProducer::new(
                crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
                    config.occlusion_producer_budget_bytes,
                    0,
                )
                .0,
            ),
            occlusion_mesh_revision: 0,
            occlusion_consumer: Default::default(),
            local_lighting: timing.measure("local_lighting", |timing| {
                super::local_lighting::LocalLightingState::new(
                    device,
                    local_lights_enabled,
                    config.local_lighting_budget_bytes,
                    Some(&mut *timing),
                )
            }),
            visibility,
            visibility_budget,
            shadow_casters_enabled: visibility_enabled,
            shadow_casters: None,
            shadow_casters_active: false,
            environment,
            lighting_bindings: None,
            sky_bindings: None,
            moon_bindings: None,
            post: timing.measure("post", |timing| {
                PostProcessor::new(
                    device,
                    output_format,
                    output_sample_count,
                    config.spatial_aa,
                    config.debug_view,
                    seed.post,
                    Some(&mut *timing),
                )
            }),
            author_post: Default::default(),
            temporal_aa: super::post::TemporalAaState::new(),
            glass: Default::default(),
            screen_ao: Default::default(),
            local_shadows: Default::default(),
            local_shadow_graph_owners: Default::default(),
            screen_ao_graph_owner: None,
            texture_streaming_graph_owners: Vec::new(),
            temporal_reactive: super::temporal_reactive::TemporalReactiveState::new(),
            hlod: Default::default(),
            pipelines,
            view_uniforms,
            uniform_bind_group,
            instance_buffers,
            geometry_pages: CreationTiming::factory(
                Some(&mut *timing),
                "scene_total",
                "scene_resources",
                "resource_factory",
                "geometry_pages",
                || {
                    resources::geometry_pages::GeometryPages::initial(
                        device,
                        config.geometry_budget_bytes,
                    )
                },
            ),
            mesh: SceneMesh::default(),
            instance_cache: Default::default(),
            bounds: Default::default(),
            primitives: timing.measure("primitives", |_| {
                cpu_profile.map_or_else(
                    || std::sync::Arc::new(PrimitiveMeshes::new()),
                    |p| p.owner.primitives.clone(),
                )
            }),
            cpu_preparation: super::cpu_preparation::SceneCpuState::new(
                cpu_profile.cloned(),
                timing.enabled(),
            ),
            lighting: SceneLighting::default(),
            active_lights: 0,
            materials: None,
            material_library: Default::default(),
            asset_meshes: HashMap::new(),
            accepted_lod_chains: Vec::new(),
            resolved_mesh_lods: HashMap::new(),
            lod_enabled,
            indirect_index_mode,
            draw_count_limit: None,
            caster_program: None,
            #[cfg(test)]
            test_fail_program_preparation: false,
            #[cfg(test)]
            test_fail_program_identity: false,
            draw_count_program_cache: None,
            draw_count_active_views: [false; MAX_VIEWPORTS],
            lod: None,
            lod_budget: crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
                config.mesh_lod_budget_bytes,
                0,
            )
            .0,
            lod_pipelines: None,
            terrain_programs: None,
            asset_controls: HashMap::new(),
            asset_terrains: HashMap::new(),
            lod_active_views: [false; MAX_VIEWPORTS],
            lod_view_history: super::visibility::lod::LodViewHistory::default(),
            targets: None,
            target_pool: Default::default(),
            surface_outputs: super::surface_outputs::SurfaceOutputState::new(),
            temporal: Default::default(),
            temporal_color_graph_owners: Vec::new(),
            surface_identity: None,
            target_budget: seed.budget,
            target_bindings: None,
            resident_texture_budget:
                crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(
                    config.resident_texture_budget_bytes,
                    0,
                )
                .0,
            shadow_sampler,
            shadow_families: Default::default(),
            shadow_geometry: Default::default(),
            shadow_graph_layout: std::sync::Arc::from([]),
            shadow_cache_owner: std::sync::Arc::new(Default::default()),
            shadow_cache_frame: None,
            pending_shadow_cache: None,
            shadow_csm_graph_owners: None,
            material_graph_layout: graph.material_layout().clone(),
            graph,
            config,
            accepted_material_texture_residency:
                crate::production::MaterialTextureResidencyPolicy::Full,
            accepted_material_texture_encoding:
                crate::production::MaterialTextureEncodingPolicy::Rgba8,
            diagnostics: initial_diagnostics::snapshot(
                device,
                config,
                [
                    gpu_timestamps,
                    visibility_enabled,
                    lod_enabled,
                    multi_draw_enabled,
                    spatial_enabled,
                ],
                degradations,
            ),
            pending_resource_updates: SceneResourceUpdateStats::default(),
            gpu_timer,
            upload_gpu_timer,
            upload_timing_index: 0,
        };
        timing.record("scene_total", started);
        Ok(renderer)
    }
}
