//! 原Facade的CPU候选准入与一次staging交换；不发布GPU成功或建立第二Renderer。
use crate::canvas_wgpu::scene::cpu_preparation::publication::invalid;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{CanvasRenderError, PreparedSceneCpu, SceneCpuProfile, WgpuCanvasRenderer},
    production::RenderAssetSnapshot,
};
impl WgpuCanvasRenderer {
    /// 原已成功Scene计入同profile quota；同设备稳定轮询借原scope，不创建新primitive。
    pub fn scene_cpu_profile(&mut self) -> Result<SceneCpuProfile, CanvasRenderError> {
        let context = self
            .gpu_context
            .as_ref()
            .ok_or(invalid("后台CPU准备要求真实共享Context"))?;
        self.scene
            .current_cpu_profile(context, self.gizmo_mode, self.world_frame)
    }
    /// 同成功几何的Play/TRS/选择及纹理-only更新沿原快路径，不再排大候选。
    pub fn scene_cpu_geometry_compatible(
        &self,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        gizmo: crate::canvas_scene::CanvasGizmoMode,
    ) -> bool {
        let Some(context) = self.gpu_context.as_ref() else {
            return false;
        };
        if context.ensure_available().is_err() {
            return false;
        }
        if self
            .scene
            .cpu_preparation
            .profile
            .as_ref()
            .is_some_and(|p| {
                !p.for_request(gizmo, self.world_frame).matches_context(
                    context,
                    self.scene.cpu_config(),
                    gizmo,
                    self.world_frame,
                )
            })
        {
            return false;
        }
        !self
            .asset_snapshot
            .render_asset_changes(assets)
            .requires_scene_rebuild()
            && self.scene_snapshot.terrain_bindings == scene.terrain_bindings
            && (!scene.objects.iter().any(|o| o.lightmap.is_some())
                || (self.scene_snapshot.same_baked_lighting(scene)
                    && self.scene_snapshot.objects == scene.objects))
            && self.scene.compatible_cpu_geometry(scene, gizmo)
    }
    /// 来源及实例兼容资格纯检查；所有错误先于staging输入交换。
    pub fn validate_prepared_scene_cpu(
        &self,
        prepared: &PreparedSceneCpu,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
    ) -> Result<(), CanvasRenderError> {
        self.validate_prepared_scene_cpu_for_frame(prepared, scene, assets, self.world_frame)
    }
    /// 世界联合安装按目标框架验候选；本检查不提前切换成功场景的原点。
    pub(super) fn validate_prepared_scene_cpu_for_frame(
        &self,
        prepared: &PreparedSceneCpu,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
        frame: crate::canvas_world::CanvasWorldFrame,
    ) -> Result<(), CanvasRenderError> {
        let context = self
            .gpu_context
            .as_ref()
            .ok_or(invalid("候选必须消费于真实共享Context"))?;
        context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        if !prepared.profile().matches_context(
            context,
            self.scene.cpu_config(),
            prepared.profile().gizmo(),
            frame,
        ) {
            return Err(invalid("设备、配置或世界原点已变"));
        }
        if self.scene.cpu_preparation.profile.is_none() {
            return Err(invalid(
                "须先捕获原成功Scene的CPU profile并收费retained，再准备候选",
            ));
        }
        if let Some(profile) = &self.scene.cpu_preparation.profile {
            if !profile
                .for_request(prepared.profile().gizmo(), frame)
                .same_scope(prepared.profile())
            {
                return Err(invalid("候选不属于原primitive/CPU quota scope"));
            }
        }
        if !prepared.matches_source_assets(assets) {
            return Err(invalid("模型、纹理、地形或依赖来源票据已变"));
        }
        prepared.validate_compatible(scene)?;
        Ok(())
    }
    /// 前置资格/静态GI费用都成功后一次移交；失败不修改scene/assets/gizmo/candidate。
    pub fn install_prepared_scene_cpu_with_sources(
        &mut self,
        mut prepared: PreparedSceneCpu,
        scene: &CanvasSceneSnapshot,
        assets: &RenderAssetSnapshot,
    ) -> Result<(), CanvasRenderError> {
        self.validate_prepared_scene_cpu(&prepared, scene, assets)?;
        prepared.replay(scene)?;
        let proof = if self.world_source_active {
            if prepared.lightmap_proof() != self.lightmap_source.proof {
                return Err(invalid("世界静态GI要求原f64来源已获准proof"));
            }
            None
        } else {
            Some(self.plan_lightmap_source(scene, assets)?)
        };
        let gizmo = prepared.profile().gizmo();
        // 世界源只移交原f64缓存；set_assets的冷失效不能丢同proof已收费成员目录。
        let proof = proof.unwrap_or_else(|| std::mem::take(&mut self.lightmap_source));
        self.set_assets(assets);
        self.install_local_scene(scene.clone(), !self.world_source_active);
        self.set_gizmo_mode(gizmo);
        self.lightmap_source = proof;
        self.scene.cpu_preparation.install(prepared);
        self.scene_dirty = true;
        Ok(())
    }
    /// Pending只表示原任务生命周期，不创建同步替代几何。
    pub fn set_scene_cpu_preparation_pending(&mut self, pending: bool) {
        self.scene.cpu_preparation.pending = pending;
    }
    /// 宿主在准备期间维持上次成功帧，不把此状态解释为设备/Shader失败。
    pub fn scene_cpu_preparation_pending(&self) -> bool {
        self.scene.cpu_preparation.pending
    }
}
