//! 恢复后的空资源基线与全域准入计划；不依赖取消前的较大容量或稳态镜像。
use super::{RecoveryInputs, SceneRecoveryPlan};
use crate::canvas_wgpu::{
    scene::{
        local_lighting::LightPlanningBase,
        resources::{SceneResourceBase, TargetFramePlan},
        EnvironmentPlanInputs, EnvironmentPlanningBase, SceneRenderer,
    },
    CanvasRenderError,
};

impl SceneRenderer {
    /// 附件、权威材质、对象/可见性和灯全部计划成功后，调用者整体prepare。
    pub(in crate::canvas_wgpu) fn plan_scene_recovery(
        &self,
        device: &wgpu::Device,
        inputs: RecoveryInputs<'_>,
        targets: TargetFramePlan,
    ) -> Result<SceneRecoveryPlan, CanvasRenderError> {
        self.validate_lod_config()?;
        let shadows = self.plan_shadow_resources(device, inputs.views)?;
        // Ready、身份和完整Cook票据也来自本次恢复计划，不借取消前的派生GPU数据。
        let environment = self.plan_environment_frame(EnvironmentPlanInputs {
            assets: &inputs.assets.environments,
            input: &inputs.scene.environment,
            has_renderable_views: targets.has_renderable_views(),
            max_chunk_bytes: inputs.max_chunk_bytes,
            base: EnvironmentPlanningBase::AuthoritativeRebuild,
            environment_replay: inputs.environment_replay,
        })?;
        let assets = self.plan_asset_upload_with_rebuild(
            inputs.assets,
            device,
            inputs.max_chunk_bytes,
            true,
        )?;
        let (mut scene, receivers) = self.plan_asset_lightmap_scene_resources(
            device,
            inputs.scene,
            inputs.gizmo_mode,
            &assets,
            SceneResourceBase::AuthoritativeRebuild,
            super::super::materials::lightmap::LightmapSceneInputs {
                assets: inputs.assets,
                source: inputs.lightmap_source,
                views: inputs.views,
            },
        )?;
        let lightmap_started = web_time::Instant::now();
        let gpu = targets
            .has_renderable_views()
            .then(|| {
                self.plan_lightmap_textures(
                    device,
                    inputs.assets,
                    &receivers,
                    super::super::textures::TexturePlanMode::AuthoritativeRebuild,
                    inputs.max_chunk_bytes,
                )
            })
            .transpose()?;
        scene.preflight_timings_mut().lightmap_textures_ns =
            super::super::elapsed_ns(lightmap_started);
        let lightmap = super::super::materials::lightmap::LightmapFramePlan {
            receivers: Some(receivers),
            gpu,
            source: inputs.lightmap_source,
        };
        let sheen = self.plan_recovery_sheen(&scene, &environment, inputs.views)?;
        let probes = self.plan_scene_reflection_probes(super::super::SceneProbeInputs {
            scene: inputs.scene,
            assets: inputs.assets,
            views: inputs.views,
            environment: &environment,
            sheen: &sheen,
            replay: inputs.environment_replay,
            max_chunk_bytes: inputs.max_chunk_bytes,
            rebuild: true,
        })?;
        let lod = self.plan_lod_resources(
            device,
            super::super::lod_frame::LodSceneView {
                mesh: scene.mesh(),
                capacities: scene.capacity_view(self),
                replace: true,
                edges_share_tone: scene.mesh().edges_share_tone(),
            },
            super::super::LodFrameInputs {
                views: inputs.views,
            },
        )?;
        let occlusion = self.plan_occlusion_resources(
            device,
            scene.mesh(),
            scene.capacity_view(self),
            true,
            scene.geometry_capacities(),
            super::super::occlusion_frame::OcclusionFrameInputs {
                views: inputs.views,
                extent: inputs.extent,
                display_style: inputs.display_style,
                lod: &lod,
            },
        )?;
        let lights = self.plan_light_frame_with_base(
            device,
            inputs.scene,
            inputs.views,
            LightPlanningBase::AuthoritativeRebuild,
        )?;
        let local_shadows =
            self.plan_recovery_local_shadows(device, &scene, inputs.scene, inputs.views)?;
        let material_graph = self.plan_material_graph_layout_with_statistics(
            assets.texture_graph_layout(),
            (
                scene.material_sampling_layout(),
                scene.material_coating_layout(),
                scene.material_specular_layout(),
                scene.material_surface_sampling_graph(),
            ),
            scene.mesh(),
            assets.normal_statistics_graph_layout(),
            assets.normal_statistics_enabled(),
        );
        let material_graph =
            super::super::material_graph_plan::with_named(material_graph, scene.named_graph());
        let material_graph =
            material_graph.with_named_parameter_replay(inputs.named_parameter_replay.to_vec());
        let material_graph =
            self.plan_material_physical_graph_layout(material_graph, assets.physical_graph_plan());
        let material_graph =
            super::super::terrain::control::combine(material_graph, scene.control_graph());
        let draw_count = self.plan_recovery_draw_count(
            device,
            &scene,
            &lod,
            inputs.views,
            inputs.display_style,
        )?;
        let casters = self.plan_shadow_caster_mesh(
            device,
            scene.mesh(),
            scene.mesh().shadow_caster_opt_in_count,
            true,
            inputs.views,
            &shadows,
        )?;
        let shadow_geometry =
            self.plan_full_shadow_geometry(&scene, inputs.views, &shadows, inputs.scene)?;
        let surface_outputs =
            self.plan_recovery_surface_outputs(device, &scene, inputs.scene, inputs.views)?;
        let auxiliary = self.plan_auxiliary_graph_layout(
            &targets,
            inputs.views,
            surface_outputs.identity_graph_buffer(),
        )?;
        let graph = self.plan_joint_frame_graph_with_lod(
            &environment,
            &probes,
            &occlusion,
            &lod,
            scene.geometry_layout(),
            &shadows,
            &casters,
            &material_graph,
            draw_count.graph_layout(),
            &auxiliary,
        )?;
        let glass = self.plan_recovery_glass(device, &scene, inputs.views)?;
        let screen_ao = self.plan_scene_screen_ao(device, inputs.views)?;
        let main_layers =
            super::super::pipeline::MainLayerDemand::from_mesh_with_reflection_probes(
                scene.mesh(),
                inputs.views,
                screen_ao.needs_program(),
                probes.enabled(),
                inputs.display_style,
            )
            .with_visibility_directory(
                inputs.views,
                scene
                    .draw_count_args_lease()
                    .filter(|_| !self.lod_enabled)
                    .map(|(_, bytes)| bytes),
            )
            .with_local_shadows(local_shadows.needs_program());
        let staging_bytes_total = [
            self.frame_uniform_staging_bytes(inputs.views),
            assets.staging_bytes(),
            scene.staging_bytes,
            lightmap.staging_bytes(),
            lights.staging_bytes,
            environment.staging_bytes,
            probes.staging_bytes,
            lod.staging_bytes,
            casters.staging_bytes(),
            shadow_geometry.staging_bytes(),
            surface_outputs.staging_bytes(),
            screen_ao.staging_bytes(inputs.views),
            local_shadows.staging_bytes(),
        ]
        .into_iter()
        .try_fold(0_u64, |total, bytes| {
            total
                .checked_add(bytes)
                .ok_or(CanvasRenderError::SceneBufferCapacityExceeded {
                    resource: "权威恢复总暂存算术",
                    required_bytes: u64::MAX,
                    max_bytes: u64::MAX - 1,
                })
        })?;
        Ok(SceneRecoveryPlan {
            lightmap,
            assets,
            scene,
            lights,
            environment,
            sheen,
            probes,
            main_layers,
            targets,
            shadows,
            shadow_geometry,
            casters,
            occlusion,
            lod,
            draw_count,
            surface_outputs,
            glass,
            screen_ao,
            local_shadows,
            graph,
            staging_bytes_total,
        })
    }
}
