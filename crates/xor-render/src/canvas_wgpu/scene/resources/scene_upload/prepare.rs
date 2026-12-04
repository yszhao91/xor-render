//! 冷完整场景的mesh/对象/材质/可见目录准入，先于GPU创建和业务状态交换。
use super::{
    CanvasGizmoMode, CanvasRenderError, CanvasSceneSnapshot, SceneRenderer, SceneResourceBase,
    SceneResourcePlan,
};
use crate::canvas_wgpu::scene::{
    bounds::SceneBounds,
    instance_buffers::InstanceBuffers,
    instances,
    mesh::{build_scene_with_lightmaps, IndirectBatchRuns, SceneMeshAssetView},
};
use crate::production::CompiledMaterialLibrary;

impl SceneRenderer {
    /// 待提交资产和其同版本LOD解析结果一起借入；不能将新网格配旧链目录。
    #[allow(clippy::too_many_arguments)] // 纯计划显式借入同版本资产及重建策略，避免隐式修改状态。
    pub(in crate::canvas_wgpu::scene) fn plan_full_scene_resources_with_lightmaps(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        assets: SceneMeshAssetView<'_>,
        material_library: &CompiledMaterialLibrary,
        base: SceneResourceBase,
        force_material_rebuild: bool,
        future_texture_quality: Option<
            crate::canvas_wgpu::scene::materials::TextureQualityView<'_>,
        >,
        lightmaps: Option<&crate::canvas_wgpu::scene::materials::lightmap::LightmapReceiverPlan>,
    ) -> Result<SceneResourcePlan, CanvasRenderError> {
        let full_started = web_time::Instant::now();
        let mut geometry_checkpoints = self
            .cpu_preparation
            .geometry_timing_enabled
            .then_some([0; 3]);
        // 初始8B也是真实allocation；低于seed的quota不应被CPU准备错误掩盖。
        drop(super::super::geometry_budget::reserve(
            self.geometry_pages.budget(),
            0,
        )?);
        instances::validate_scene(scene)?;
        let prepared_cpu = self.cpu_geometry(scene, gizmo_mode, &assets, lightmaps)?;
        super::timings::geometry_checkpoint(&mut geometry_checkpoints, 0, full_started);
        let (mut next_mesh, worker_receipt, mut cpu_geometry_lease) =
            if let Some(prepared) = prepared_cpu {
                let receipt = prepared.receipt;
                let mut mesh = prepared.mesh;
                // worker分页仍在receipt里；本次Main只消费，不把后台4秒减前台clock。
                mesh.geometry_paging_cpu_ns = 0;
                (mesh, Some(receipt), Some(prepared.geometry_lease))
            } else {
                (
                    build_scene_with_lightmaps(
                        scene,
                        gizmo_mode,
                        &self.primitives,
                        SceneMeshAssetView {
                            meshes: assets.meshes,
                            terrains: assets.terrains,
                            controls: assets.controls,
                            lods: assets.lods,
                            max_buffer_size: assets.max_buffer_size,
                            geometry_page_bytes: assets.geometry_page_bytes,
                            geometry_prepare_limit_bytes: assets.geometry_prepare_limit_bytes,
                            lod_enabled: assets.lod_enabled,
                            cancel: None,
                            joint_cpu_limit: None,
                        },
                        material_library,
                        self.pipelines.storage_instances,
                        lightmaps,
                    )?,
                    None,
                    None,
                )
            };
        super::timings::geometry_checkpoint(&mut geometry_checkpoints, 1, full_started);
        if !super::super::super::alpha_coverage::source::supported(device)
            && next_mesh.batches.iter().any(|b| {
                b.material.surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash
            })
        {
            return Err(CanvasRenderError::InvalidSceneMaterial {
                reason:
                    "面积AlphaHash首批要求Storage及至少14个跨阶段变量，保留HardCutoff或更换设备",
            });
        }
        super::super::super::materials::named::prepare_mesh(
            &mut next_mesh,
            self.pipelines.storage_instances,
            device.limits().min_uniform_buffer_offset_alignment,
            assets.geometry_prepare_limit_bytes,
        )?;
        if worker_receipt.is_none() {
            super::super::super::material_programs::AuthorMeshPrograms::preflight(
                &next_mesh,
                assets.geometry_prepare_limit_bytes,
            )?;
            super::super::super::material_programs::AuthorMeshPrograms::prepare(
                &mut next_mesh,
                self.pipelines.storage_instances,
            )?;
        }
        if self.indirect_index_mode
            == super::super::super::visibility::IndirectIndexMode::GlobalFirstInstance
        {
            // Worker来源也须在真实named描述完成后建立兼容段，不能沿用全零临时签名。
            next_mesh.indirect_runs = IndirectBatchRuns::build(&next_mesh)?;
        }
        if cpu_geometry_lease.is_none() {
            cpu_geometry_lease = self.cpu_preparation.reserve_mesh(&next_mesh)?;
        }
        for value in &next_mesh.material_parameters {
            value
                .validate()
                .map_err(|reason| CanvasRenderError::InvalidSceneMaterial { reason })?;
        }
        for (instance, owner) in next_mesh.instances.iter().zip(&next_mesh.instance_objects) {
            instances::validate_instance(instance, owner.as_deref().unwrap_or("__xor_gizmo"))?;
        }
        let limits = device.limits();
        super::timings::geometry_checkpoint(&mut geometry_checkpoints, 2, full_started);
        let geometry_plan = self.geometry_pages.plan(
            &limits,
            &self.mesh.geometry_pages,
            &next_mesh.geometry_pages,
            base,
        )?;
        let geometry_with_paging_ns = crate::canvas_wgpu::scene::elapsed_ns(full_started);
        let bounds_started = web_time::Instant::now();
        let mut bounds =
            SceneBounds::build_with_lods(scene, &self.primitives, assets.meshes, assets.lods)?;
        let deformed = self.plan_skin_bounds(
            &next_mesh,
            scene,
            &bounds,
            super::super::super::bounds::BoundsChanges::empty(),
            None,
        )?;
        bounds.commit(deformed);
        bounds.install_hlod_bounds(&next_mesh.hlod, assets.geometry_prepare_limit_bytes)?;
        let visibility_plan = self
            .visibility
            .as_ref()
            .map(|visibility| visibility.plan_mesh(&device.limits(), &next_mesh, &bounds))
            .transpose()?;
        let instance_plan = match base {
            SceneResourceBase::Current => self.instance_buffers.plan(
                device,
                scene,
                &next_mesh,
                self.mesh.instances != next_mesh.instances,
                &bounds,
            )?,
            SceneResourceBase::AuthoritativeRebuild => InstanceBuffers::plan_initial(
                &limits,
                self.pipelines.storage_instances,
                self.visibility.is_some() || self.lod_enabled,
                scene,
                &next_mesh,
                &bounds,
                self.instance_buffers.resource_budget(),
            )?,
        };
        let bounds_visibility_ns = crate::canvas_wgpu::scene::elapsed_ns(bounds_started);
        let material_started = web_time::Instant::now();
        let mut material_binding_plan = super::super::super::materials::MaterialBindingPlan::plan(
            self.materials.as_ref(),
            &next_mesh.batches,
            self.pipelines.storage_instances,
            force_material_rebuild,
            self.instance_buffers.resource_budget(),
            future_texture_quality,
        )?;
        material_binding_plan.plan_named(
            self.materials.as_ref(),
            next_mesh.named_parameter_cells.clone(),
            self.pipelines.storage_instances,
            self.instance_buffers.resource_budget(),
            &limits,
        )?;
        // 新法线payload与本次已保留冷几何共享原CPU上限，不创建作者normal副本。
        let retained = next_mesh
            .geometry_page_cpu_capacity_bytes
            .checked_add(
                next_mesh.vertices.capacity() as u64
                    * std::mem::size_of::<super::super::super::mesh::SceneVertex>() as u64,
            )
            .and_then(|n| n.checked_add(next_mesh.indices.capacity() as u64 * 4))
            .ok_or(super::super::super::terrain::surface_normals::invalid())?;
        material_binding_plan.normals =
            super::super::super::materials::MaterialGpuCache::plan_terrain_normals(
                if base == SceneResourceBase::AuthoritativeRebuild {
                    None
                } else {
                    self.materials.as_ref()
                },
                scene,
                &next_mesh.batches,
                assets.meshes,
                assets.terrains,
                self.instance_buffers.resource_budget(),
                &self.resident_texture_budget,
                &limits,
                assets.geometry_prepare_limit_bytes.saturating_sub(retained),
            )?;
        material_binding_plan.controls =
            super::super::super::materials::MaterialGpuCache::plan_terrain_controls(
                if base == SceneResourceBase::AuthoritativeRebuild {
                    None
                } else {
                    self.materials.as_ref()
                },
                &next_mesh.batches,
                assets.controls,
                &self.resident_texture_budget,
                &limits,
            )?;
        let staging_bytes = super::staging::checked_staging_sum([
            material_binding_plan.named_staging_bytes(),
            material_binding_plan.controls.staging_bytes(),
            material_binding_plan.normals.staging_bytes(),
            instance_plan.staging_bytes()?,
            geometry_plan.staging_bytes(),
            visibility_plan
                .as_ref()
                .map_or(0, |plan| plan.staging_bytes),
        ])?;
        let mut cpu_timings = super::FullSceneCpuTimings {
            geometry_with_paging_ns,
            geometry_checkpoints,
            bounds_visibility_ns,
            material_normals_ns: crate::canvas_wgpu::scene::elapsed_ns(material_started),
            plan_ns: crate::canvas_wgpu::scene::elapsed_ns(full_started),
            preflight: Default::default(),
        };
        if let Some(receipt) = worker_receipt {
            cpu_timings.preflight.with_worker_receipt(receipt);
        }
        Ok(SceneResourcePlan {
            cpu_geometry_lease,
            base,
            next_mesh,
            bounds,
            geometry_plan,
            visibility_plan,
            instance_plan,
            material_binding_plan,
            cpu_timings,
            staging_bytes,
        })
    }
}

impl SceneRenderer {
    /// 旧入口保持无Lightmap冷目录；生产新入口由唯一父计划显式借同proof receiver。
    #[expect(
        clippy::too_many_arguments,
        reason = "保留原实际消费者签名，新能力不改变旧无绑定语义"
    )]
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn plan_full_scene_resources_with_assets(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
        assets: SceneMeshAssetView<'_>,
        library: &CompiledMaterialLibrary,
        base: SceneResourceBase,
        force: bool,
        quality: Option<crate::canvas_wgpu::scene::materials::TextureQualityView<'_>>,
    ) -> Result<SceneResourcePlan, CanvasRenderError> {
        self.plan_full_scene_resources_with_lightmaps(
            device, scene, gizmo, assets, library, base, force, quality, None,
        )
    }
}
