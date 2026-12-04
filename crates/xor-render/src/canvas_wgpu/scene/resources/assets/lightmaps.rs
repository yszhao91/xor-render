//! Lightmap资格与原资产/mesh计划同版；取消恢复借明确空GPU基线。
use super::*;
use crate::canvas_wgpu::scene::materials::lightmap::{LightmapReceiverPlan, LightmapSceneInputs};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_asset_lightmap_scene_resources(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
        assets: &AssetUploadPlan,
        base: crate::canvas_wgpu::scene::SceneResourceBase,
        inputs: LightmapSceneInputs<'_>,
    ) -> Result<(SceneResourcePlan, LightmapReceiverPlan), CanvasRenderError> {
        let started = web_time::Instant::now();
        let mut receivers = self.plan_lightmap_receivers(device, scene, inputs)?;
        let receiver_ns = super::super::super::elapsed_ns(started);
        let mut plan = self.plan_full_scene_resources_with_lightmaps(
            device,
            scene,
            gizmo,
            super::super::super::mesh::SceneMeshAssetView {
                meshes: &assets.meshes,
                terrains: &assets.terrains,
                controls: &assets.controls,
                lods: &assets.resolved_lods,
                max_buffer_size: device.limits().max_buffer_size,
                geometry_page_bytes: self.config.geometry_page_bytes,
                geometry_prepare_limit_bytes: self.config.geometry_budget_bytes,
                lod_enabled: self.lod_enabled,
                cancel: None,
                joint_cpu_limit: None,
            },
            &assets.materials,
            base,
            true,
            Some(super::super::super::materials::TextureQualityView {
                textures: assets.textures.residency_directory(),
                sampling_metadata: assets.textures.sampling_metadata(),
                mip_provenances: assets.textures.mip_provenances(),
                normal_statistics_flags: assets.textures.normal_statistics_flags(),
            }),
            Some(&receivers),
        )?;
        let started = web_time::Instant::now();
        receivers.filter_actual_mesh(plan.mesh());
        let preflight = plan.preflight_timings_mut();
        // 资产阶段只继承自身三域；不能覆盖Full已消费候选携带的worker receipt。
        preflight.asset_validation_ns = assets.cpu_timings.asset_validation_ns;
        preflight.asset_textures_ns = assets.cpu_timings.asset_textures_ns;
        preflight.asset_directory_ns = assets.cpu_timings.asset_directory_ns;
        preflight.lightmap_receivers_ns =
            receiver_ns.saturating_add(super::super::super::elapsed_ns(started));
        Ok((plan, receivers))
    }
}
