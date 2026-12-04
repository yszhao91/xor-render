//! 来源缓存兼容性决定路线；纯拒绝不改变缓存、dirty、GPU 或持久诊断。
use super::{SceneUpdatePlan, SceneUpdateRequest, UpdateKind};
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::{
    scene::{elapsed_ns, instances, SceneRenderer},
    CanvasRenderError,
};
use web_time::Instant;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_update_lightmapped(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
        request: SceneUpdateRequest<'_>,
        future_texture_quality: Option<
            crate::canvas_wgpu::scene::materials::TextureQualityView<'_>,
        >,
        lightmaps: Option<crate::canvas_wgpu::scene::materials::lightmap::LightmapSceneInputs<'_>>,
    ) -> Result<
        (
            SceneUpdatePlan,
            Option<crate::canvas_wgpu::scene::materials::lightmap::LightmapReceiverPlan>,
        ),
        CanvasRenderError,
    > {
        let force = lightmaps.is_some_and(|i| self.lightmap_source_changed(i));
        let mut receivers = None;
        // 稳定帧既不遍历对象，也不启动阶段时钟或临时 Vec。
        if matches!(&request, SceneUpdateRequest::Clean)
            && future_texture_quality.is_none()
            && !force
        {
            return Ok((
                SceneUpdatePlan {
                    normal_updates: None,
                    kind: UpdateKind::Clean,
                    planning_cpu_ns: 0,
                    residency_bindings: None,
                },
                None,
            ));
        }
        let started = Instant::now();
        let control_changed = scene.terrain_bindings.iter().any(|b| {
            let wanted = b
                .control_map
                .as_deref()
                .and_then(|k| self.asset_controls.get(k))
                .map(super::super::super::terrain::control::ControlSourceKey::from_asset);
            let mut found = false;
            let different = self
                .mesh
                .batches
                .iter()
                .filter(|batch| {
                    batch
                        .material_key
                        .normal_key()
                        .is_some_and(|n| n.object == b.object_id)
                })
                .any(|batch| {
                    found = true;
                    batch.material_key.control_key() != wanted.as_ref()
                });
            different || b.control_map.is_some() && (!found || wanted.is_none())
        }) || self.mesh.batches.iter().any(|batch| {
            batch.material_key.control_key().is_some()
                && batch.material_key.normal_key().is_some_and(|n| {
                    !scene
                        .terrain_bindings
                        .iter()
                        .any(|b| b.object_id == n.object && b.control_map.is_some())
                })
        });
        let fast = if force || control_changed {
            None
        } else {
            match request {
                SceneUpdateRequest::Clean => Some(UpdateKind::Clean),
                SceneUpdateRequest::Full => {
                    instances::validate_scene(scene)?;
                    if !self
                        .mesh
                        .hlod
                        .matches(scene, self.config.geometry_budget_bytes)
                        .map_err(super::super::super::hlod::error::map)?
                    {
                        None
                    } else {
                        self.plan_full_instance_update(device, scene, gizmo)?
                            .map(|plan| UpdateKind::FullInstances(Box::new(plan)))
                    }
                }
                SceneUpdateRequest::Delta(indices) => self
                    .plan_delta_instance_update(device, scene, indices, gizmo)?
                    .map(|plan| UpdateKind::Delta(Box::new(plan))),
            }
        };
        let mut kind = if let Some(plan) = fast {
            plan
        } else {
            let receiver_started = Instant::now();
            receivers = lightmaps
                .map(|i| self.plan_lightmap_receivers(device, scene, i))
                .transpose()?;
            let receiver_ns = elapsed_ns(receiver_started);
            let mut full = self.plan_full_scene_resources_with_lightmaps(
                device,
                scene,
                gizmo,
                super::super::super::mesh::SceneMeshAssetView {
                    meshes: &self.asset_meshes,
                    terrains: &self.asset_terrains,
                    controls: &self.asset_controls,
                    lods: &self.resolved_mesh_lods,
                    max_buffer_size: device.limits().max_buffer_size,
                    geometry_page_bytes: self.config.geometry_page_bytes,
                    geometry_prepare_limit_bytes: self.config.geometry_budget_bytes,
                    lod_enabled: self.lod_enabled,
                    cancel: None,
                    joint_cpu_limit: None,
                },
                &self.material_library,
                super::super::SceneResourceBase::Current,
                future_texture_quality.is_some(),
                future_texture_quality,
                receivers.as_ref(),
            )?;
            full.preflight_timings_mut().lightmap_receivers_ns = receiver_ns;
            UpdateKind::Full(Box::new(full))
        };
        // 仅质量变更复用真实几何/实例路线；参数Delta提交后再绑定同版未来纹理。
        let mut residency_bindings = if !matches!(&kind, UpdateKind::Full(_)) {
            future_texture_quality
                .map(|scales| {
                    super::super::super::materials::MaterialBindingPlan::plan(
                        self.materials.as_ref(),
                        &self.mesh.batches,
                        self.pipelines.storage_instances,
                        true,
                        self.instance_buffers.resource_budget(),
                        Some(scales),
                    )
                })
                .transpose()?
        } else {
            None
        };
        if let Some(bindings) = &mut residency_bindings {
            bindings.controls =
                super::super::super::materials::MaterialGpuCache::plan_terrain_controls(
                    self.materials.as_ref(),
                    &self.mesh.batches,
                    &self.asset_controls,
                    &self.resident_texture_budget,
                    &device.limits(),
                )?;
        }
        if let Some(plan) = &mut receivers {
            if let UpdateKind::Full(full) = &mut kind {
                let filter_started = Instant::now();
                plan.filter_actual_mesh(full.mesh());
                let timings = full.preflight_timings_mut();
                timings.lightmap_receivers_ns = timings
                    .lightmap_receivers_ns
                    .saturating_add(elapsed_ns(filter_started));
            }
        }
        let normal_updates = if matches!(&kind, UpdateKind::Full(_)) {
            None
        } else {
            Some(
                super::super::super::materials::MaterialGpuCache::plan_terrain_normals(
                    self.materials.as_ref(),
                    scene,
                    &self.mesh.batches,
                    &self.asset_meshes,
                    &self.asset_terrains,
                    self.instance_buffers.resource_budget(),
                    &self.resident_texture_budget,
                    &device.limits(),
                    0,
                )?,
            )
        };
        Ok((
            SceneUpdatePlan {
                normal_updates,
                kind,
                planning_cpu_ns: elapsed_ns(started),
                residency_bindings,
            },
            receivers,
        ))
    }
}
