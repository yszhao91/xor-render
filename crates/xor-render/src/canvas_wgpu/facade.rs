//! 场景/资产修订及相机交互公共接口；帧执行保持独立。
use super::*;
mod animation;
mod assets;
mod camera;
mod cpu_preparation;
mod environment;
mod environment_preparation;
pub(super) mod lightmap;
mod post_settings;
mod resource_diagnostics;
mod simulation;
mod texture_encoding;
mod texture_residency;
mod tiles;
mod world;
pub use world::CanvasWorldCancellation;

impl WgpuCanvasRenderer {
    /// 原子替换宿主场景快照；相同快照不会重建 GPU 网格。
    pub fn set_scene(&mut self, scene: &CanvasSceneSnapshot) -> bool {
        if &self.scene_snapshot == scene
            && self.world_frame == Default::default()
            && !self.world_source_active
            && !self.camera_rebind_required
        {
            return false;
        }
        self.replace_scene(scene.clone());
        true
    }

    /// 接管宿主已经判定为变化的场景，跳过深比较和二次克隆。
    pub fn replace_scene(&mut self, scene: CanvasSceneSnapshot) {
        let rebased = self.world_frame.origin() != [0.0; 3];
        if rebased {
            self.retire_world_interactions();
            self.scene.reset_identity_scope(None);
            self.scene_dirty = true;
        }
        self.world_frame = Default::default();
        self.install_local_scene(scene, true);
        self.world_source_active = false;
    }

    /// 世界入口先纯解析严格相机，关闭兼容夹值；其他场景提交状态仍走同一权威。
    pub(super) fn install_local_scene(
        &mut self,
        scene: CanvasSceneSnapshot,
        apply_legacy_camera: bool,
    ) {
        self.update_lightmap_source_for_local_scene(&scene);
        self.scene.invalidate_hlod_world_sources();
        self.source_cursor = None;
        let changes = self.scene_snapshot.changes_to(&scene);
        let had_pending_instances = !self.pending_instances.is_empty();
        self.pending_instances.clear();
        self.scene_revision = self.scene_revision.saturating_add(1);
        self.object_indices = scene
            .objects
            .iter()
            .enumerate()
            .map(|(index, object)| (object.id.clone(), index))
            .collect();
        // 返回局部入口时即使作者参数相同，也重新应用该入口的兼容相机合同。
        if apply_legacy_camera
            && (changes.camera || self.world_source_active || self.camera_rebind_required)
        {
            if let Some(camera) = scene.camera {
                self.camera.apply_scene_camera(camera);
            }
        }
        if apply_legacy_camera {
            self.camera_rebind_required = false;
        }
        self.environment_source_dirty |=
            self.scene_snapshot.environment.asset_key != scene.environment.asset_key;
        self.environment_params_dirty |= changes.environment;
        self.scene_snapshot = scene;
        self.scene_dirty |= changes.mesh || had_pending_instances;
        self.lighting_dirty |= changes.lighting;
        self.temporal_shading_dirty |= changes.lighting;
    }

    pub fn set_gizmo_mode(&mut self, mode: CanvasGizmoMode) -> bool {
        if self.gizmo_mode == mode {
            return false;
        }
        self.gizmo_mode = mode;
        self.scene_dirty = true;
        true
    }

    /// 设置当前指针解释模式；建模工具可复用工作平面投影而不侵入渲染器。
    pub fn set_interaction_mode(&mut self, mode: CanvasInteractionMode) -> bool {
        if self.interaction_mode == mode {
            return false;
        }
        self.interaction_mode = mode;
        true
    }

    /// 切换真实 GPU 显示样式；不会使场景或资产缓存失效。
    pub fn set_display_style(&mut self, style: CanvasDisplayStyle) -> bool {
        if self.display_style == style {
            return false;
        }
        self.display_style = style;
        true
    }

    /// 返回当前真实 GPU 显示样式。
    pub const fn display_style(&self) -> CanvasDisplayStyle {
        self.display_style
    }

    /// 控制选中/悬停的网格边线与表面染色；不清除选区、拾取或操作轴。
    /// 默认保持工具宿主原策略；编辑器纯Lit由宿主显式关闭。
    pub fn set_interaction_highlights(&mut self, enabled: bool) -> bool {
        if self.interaction_highlights == enabled {
            return false;
        }
        self.interaction_highlights = enabled;
        self.temporal_shading_dirty = true;
        true
    }

    /// 返回当前交互网格表现开关，不能将其当作GPU已完成的回执。
    pub const fn interaction_highlights(&self) -> bool {
        self.interaction_highlights
    }

    /// 返回当前由渲染器持有的权威场景快照。
    pub fn scene_snapshot(&self) -> &CanvasSceneSnapshot {
        &self.scene_snapshot
    }

    pub fn diagnostics(&self) -> &ProductionFrameDiagnostics {
        self.scene.diagnostics()
    }
}
