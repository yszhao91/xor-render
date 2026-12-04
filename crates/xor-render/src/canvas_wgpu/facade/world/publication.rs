//! 世界源和 CPU 候选共享原准入/安装；所有可失败步骤先于任何可见状态交换。
use super::{prepare_world_scene, world_error, PreparedWorldScene};
use crate::{
    canvas_wgpu::{
        facade::lightmap::LightmapSourceCache,
        scene::{cpu_preparation::publication::invalid, HlodWorldSourcePlan},
        CanvasRenderError, PreparedSceneCpu, WgpuCanvasRenderer,
    },
    canvas_world::{CanvasWorldError, CanvasWorldFrame, CanvasWorldSceneSnapshot},
    production::RenderAssetSnapshot,
};

pub(super) struct WorldScenePublication {
    local: PreparedWorldScene,
    frame: CanvasWorldFrame,
    sources: HlodWorldSourcePlan,
    lightmap: LightmapSourceCache,
}

impl WgpuCanvasRenderer {
    /// 联合安装后台世界候选、对应资产及目标坐标框架；旧原点不必提前改变。
    /// 候选须来自本 renderer 的 scene_cpu_profile，再用 for_request 选择目标框架。
    /// 失败保留当前场景、资源、相机及交互；成功仅移交 staging，GPU 成功仍以提交为准。
    pub fn install_prepared_world_scene_cpu_with_sources(
        &mut self,
        mut prepared: PreparedSceneCpu,
        source: &CanvasWorldSceneSnapshot,
        assets: &RenderAssetSnapshot,
        frame: CanvasWorldFrame,
    ) -> Result<(), CanvasRenderError> {
        let publication = self
            .plan_world_publication(source, frame, assets, true)
            .map_err(world_error)?
            .ok_or(invalid("世界候选缺少联合发布计划"))?;
        self.validate_prepared_scene_cpu_for_frame(
            &prepared,
            &publication.local.scene,
            assets,
            frame,
        )?;
        if prepared.lightmap_proof() != publication.lightmap.proof {
            return Err(invalid("候选静态GI证明与目标f64作者来源不一致"));
        }
        prepared.replay(&publication.local.scene)?;
        let gizmo = prepared.profile().gizmo();
        // 从这里开始只交换已经获准的输入；资产冷失效后再安装同版世界证明。
        self.set_assets(assets);
        self.install_world_publication(publication);
        self.set_gizmo_mode(gizmo);
        self.scene.cpu_preparation.install(prepared);
        self.scene_dirty = true;
        Ok(())
    }

    pub(super) fn plan_world_publication(
        &self,
        source: &CanvasWorldSceneSnapshot,
        frame: CanvasWorldFrame,
        assets: &RenderAssetSnapshot,
        reinstall_cpu: bool,
    ) -> Result<Option<WorldScenePublication>, CanvasWorldError> {
        // f64 作者源验证不能由量化后的局部对象替代。
        let flags = crate::production::verify_hlod_source_proofs(
            source,
            assets,
            self.scene.hlod_source_work_limit(),
        )
        .map_err(|e| CanvasWorldError::InvalidHlod(e.to_string()))?;
        let lightmap = self
            .plan_lightmap_source(source, assets)
            .map_err(|e| CanvasWorldError::InvalidLightmap(e.to_string()))?;
        let same_lightmap = self.lightmap_source.proof == lightmap.proof;
        let same_sources = self.scene.hlod_world_sources_match(&flags);
        let local = prepare_world_scene(
            source,
            frame,
            self.world_frame,
            &self.scene_snapshot,
            self.world_source_active,
        )?;
        let local = match local {
            None if !reinstall_cpu && same_sources && same_lightmap => return Ok(None),
            None => PreparedWorldScene {
                scene: self.scene_snapshot.clone(),
                camera: None,
                rebased: false,
            },
            Some(local) => local,
        };
        let sources = self
            .scene
            .plan_hlod_world_sources(flags)
            .map_err(|e| CanvasWorldError::InvalidHlod(e.to_string()))?;
        Ok(Some(WorldScenePublication {
            local,
            frame,
            sources,
            lightmap,
        }))
    }

    pub(super) fn install_world_publication(&mut self, publication: WorldScenePublication) {
        let WorldScenePublication {
            local,
            frame,
            sources,
            lightmap,
        } = publication;
        if local.rebased {
            let from = self.world_frame.origin();
            let to = frame.origin();
            let delta = self
                .world_source_active
                .then(|| std::array::from_fn(|i| from[i] - to[i]));
            self.scene.reset_identity_scope(delta);
            self.scene_dirty = true;
            self.retire_world_interactions();
        }
        self.install_local_scene(local.scene, false);
        self.scene.install_hlod_world_sources(sources);
        self.lightmap_source = lightmap;
        if let Some(camera) = local.camera {
            self.camera.apply_validated_view_camera(camera);
        }
        self.world_frame = frame;
        self.world_source_active = true;
    }
}
