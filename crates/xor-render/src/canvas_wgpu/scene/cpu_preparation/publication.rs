//! CPU候选只在原成功Scene事务消费；旧逻辑/物理目录的容量凭证随原mesh退役。
use super::super::{
    materials::lightmap::LightmapReceiverPlan, mesh::SceneMeshAssetView, SceneRenderer,
};
use super::{budget, PreparedSceneCpu, SceneCpuProfile};
use crate::{
    canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot},
    canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError},
};
use std::cell::RefCell;

pub(in crate::canvas_wgpu) struct SceneCpuState {
    pub(in crate::canvas_wgpu) profile: Option<SceneCpuProfile>,
    /// 复用原构造探针的开关快照；不逐帧读取环境或持有独立计时Owner。
    pub(in crate::canvas_wgpu::scene) geometry_timing_enabled: bool,
    pub(super) candidate: RefCell<Option<Box<PreparedSceneCpu>>>,
    pub(in crate::canvas_wgpu::scene) source_directory_lease: Option<ResourceLease>,
    retained: Option<ResourceLease>,
    pub(in crate::canvas_wgpu) pending: bool,
}
impl SceneCpuState {
    pub(in crate::canvas_wgpu) fn new(
        profile: Option<SceneCpuProfile>,
        geometry_timing_enabled: bool,
    ) -> Self {
        Self {
            profile,
            geometry_timing_enabled,
            candidate: RefCell::new(None),
            retained: None,
            source_directory_lease: None,
            pending: false,
        }
    }
    pub(in crate::canvas_wgpu) fn install(&mut self, prepared: PreparedSceneCpu) {
        self.profile = Some(prepared.profile.clone());
        *self.candidate.get_mut() = Some(Box::new(prepared));
        self.pending = false;
    }
    /// 同步冷回退也沿原Profile预算；legacy无Profile不伪造另一个CPU账本。
    pub(in crate::canvas_wgpu::scene) fn reserve_mesh(
        &self,
        mesh: &super::super::mesh::SceneMesh,
    ) -> Result<Option<ResourceLease>, CanvasRenderError> {
        let Some(profile) = &self.profile else {
            return Ok(None);
        };
        let bytes = budget::mesh_bytes(mesh);
        let mut reservation = profile.owner.budget.reserve(bytes).map_err(budget::error)?;
        Ok(Some(reservation.lease(bytes).map_err(budget::error)?))
    }
    pub(in crate::canvas_wgpu) fn commit(&mut self, lease: Option<ResourceLease>) {
        self.retained = lease;
    }
}
impl PreparedSceneCpu {
    /// Facade只借资格结果，内部实例计划不跨出Scene域。
    pub(in crate::canvas_wgpu) fn validate_compatible(
        &self,
        scene: &CanvasSceneSnapshot,
    ) -> Result<(), CanvasRenderError> {
        self.compatible(scene).map(|_| ())
    }
    fn compatible(
        &self,
        scene: &CanvasSceneSnapshot,
    ) -> Result<super::super::instances::InstanceChanges, CanvasRenderError> {
        if self.scene.terrain_bindings != scene.terrain_bindings
            || self.scene.hlod_groups != scene.hlod_groups
        {
            return Err(invalid("地形或HLOD作者目录已变"));
        }
        let changes = self
            .instances
            .plan_with_mesh(scene, self.profile.gizmo, &self.mesh)
            .ok_or(invalid("来源、材质分批或对象目录已变"))?;
        // 数值材质变更沿原Full请求重新准备；本候选只重播原可证明兼容的实例。
        if changes.sources_remapped
            && (!self.mesh.skinning.actors.is_empty() || !self.mesh.hlod.groups.is_empty())
        {
            return Err(invalid("动态/HLOD源重排需要原完整来源装配"));
        }
        if !changes.materials.is_empty() {
            return Err(invalid("候选之后材质参数已变，需要重新准备"));
        }
        if scene.objects.iter().any(|o| o.lightmap.is_some())
            && (!self.scene.same_baked_lighting(scene) || self.scene.objects != scene.objects)
        {
            return Err(invalid("静态GI作者源已变，需要原完整proof重新准备"));
        }
        Ok(changes)
    }
    pub(in crate::canvas_wgpu) fn replay(
        &mut self,
        scene: &CanvasSceneSnapshot,
    ) -> Result<(), CanvasRenderError> {
        let changes = self.compatible(scene)?;
        for (slot, instance) in changes.writes {
            self.mesh.replace_instance(slot as usize, instance);
        }
        self.scene = scene.clone();
        Ok(())
    }
}
pub(in crate::canvas_wgpu) fn invalid(reason: &'static str) -> CanvasRenderError {
    CanvasRenderError::SceneCpuPreparationInvalid { reason }
}

/// 只有Full计划消费候选，实例快路径仍由原PersistentInstances证明；没有候选绝不偷偷同步builder。
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn cpu_geometry(
        &self,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
        assets: &SceneMeshAssetView<'_>,
        lightmaps: Option<&LightmapReceiverPlan>,
    ) -> Result<Option<PreparedSceneCpu>, CanvasRenderError> {
        if self.cpu_preparation.profile.is_none() {
            return Ok(None);
        }
        let mut candidate = self.cpu_preparation.candidate.borrow_mut();
        let prepared = candidate
            .as_mut()
            .ok_or(CanvasRenderError::ScenePreparationPending)?;
        if gizmo != prepared.profile.gizmo
            || self.lod_enabled != prepared.profile.lod
            || self.indirect_index_mode != prepared.profile.indirect
            || self.pipelines.storage_instances != prepared.profile.storage
        {
            return Err(invalid("候选和原Renderer有效布局资格不一致"));
        }
        if prepared
            .assets
            .meshes
            .iter()
            .any(|m| assets.meshes.get(&m.key) != Some(m))
            || assets.meshes.len() != prepared.assets.meshes.len()
        {
            return Err(invalid("候选模型来源已变"));
        }
        for binding in &prepared.scene.terrain_bindings {
            if prepared
                .assets
                .terrain_grids
                .iter()
                .filter(|p| p.mesh_key() == binding.mesh_key())
                .any(|p| assets.terrains.get(p.mesh_key()) != Some(p))
            {
                return Err(invalid("候选地形高度源已变"));
            }
            if let Some(key) = &binding.control_map {
                if prepared.assets.terrain_control(key) != assets.controls.get(key) {
                    return Err(invalid("候选地表控制源已变"));
                }
            }
        }
        for object in scene.objects.iter().filter(|o| o.lightmap.is_some()) {
            {
                let expected = lightmaps
                    .and_then(|p| p.binding(&object.id))
                    .map(|b| b.resource_key(prepared.profile.storage));
                for (i, owner) in prepared.mesh.instance_objects.iter().enumerate() {
                    if owner.as_deref() == Some(object.id.as_str()) {
                        let batch = prepared
                            .mesh
                            .batches
                            .iter()
                            .find(|b| b.instances.contains(&(i as u32)));
                        let expected = expected.as_ref().filter(|_| {
                            batch.is_some_and(|b| {
                                super::super::materials::lightmap::diffuse::receives_diffuse(
                                    &b.material,
                                )
                            })
                        });
                        if batch.and_then(|b| b.material_key.lightmap()) != expected {
                            return Err(invalid("候选与最终静态GI receiver证明不一致"));
                        }
                    }
                }
            }
        }
        prepared.replay(scene)?;
        Ok(candidate.take().map(|p| *p))
    }
    /// 沿原实例/HLod资格判可否复用成功几何，不按总revision推测。
    pub(in crate::canvas_wgpu) fn compatible_cpu_geometry(
        &self,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
    ) -> bool {
        self.mesh
            .hlod
            .matches(scene, self.config.geometry_budget_bytes)
            .unwrap_or(false)
            && self
                .instance_cache
                .plan_with_mesh(scene, gizmo, (&self.mesh, &self.instance_buffers))
                .is_some_and(|changes| {
                    !changes.sources_remapped
                        || (self.mesh.skinning.actors.is_empty()
                            && self.mesh.hlod.groups.is_empty())
                })
    }
    pub(in crate::canvas_wgpu) fn cpu_config(&self) -> crate::production::ProductionRendererConfig {
        self.config
    }
    pub(in crate::canvas_wgpu) fn current_cpu_profile(
        &mut self,
        context: &std::sync::Arc<xor_gpu::GpuContext>,
        gizmo: CanvasGizmoMode,
        world: crate::canvas_world::CanvasWorldFrame,
    ) -> Result<SceneCpuProfile, CanvasRenderError> {
        if let Some(p) = &self.cpu_preparation.profile {
            return Ok(p.for_request(gizmo, world));
        }
        let profile = SceneCpuProfile::with_primitives(
            context,
            self.config,
            gizmo,
            world,
            self.primitives.clone(),
        )?;
        self.adopt_cpu_profile(profile.clone())?;
        Ok(profile)
    }
    /// 原已成功mesh加入同CPU quota后才能允许后台热替换，不能以retained=0逃避联合额度。
    pub(in crate::canvas_wgpu) fn adopt_cpu_profile(
        &mut self,
        profile: SceneCpuProfile,
    ) -> Result<(), CanvasRenderError> {
        if self.cpu_preparation.profile.is_some() {
            return Ok(());
        }
        let bytes =
            budget::mesh_bytes(&self.mesh).saturating_add(self.instance_cache.capacity_bytes());
        let mut reserve = profile.owner.budget.reserve(bytes).map_err(budget::error)?;
        let lease = reserve.lease(bytes).map_err(budget::error)?;
        self.cpu_preparation.profile = Some(profile);
        self.cpu_preparation.retained = Some(lease);
        Ok(())
    }
}
