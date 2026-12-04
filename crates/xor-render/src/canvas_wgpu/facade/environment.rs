//! 环境强度/旋转/模式发布只触及自身权威值，不重建对象索引。
use crate::{
    canvas_scene::{CanvasSceneEnvironment, CanvasSceneEnvironmentUpdate},
    canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer},
};

impl WgpuCanvasRenderer {
    /// 分帧环境尚未整体显示时为true，宿主据此安排后续帧或完成通知重绘。
    /// 此查询不轮询GPU、不推进候选、不承诺完成帧数。
    pub fn environment_update_pending(&self) -> bool {
        self.scene.bounded_environment_updates()
            && (self.environment_source_dirty
                || self.environment_params_dirty
                || self.scene.environment_update_pending())
    }

    /// 有界标量输入先规范验证；非法输入不修改快照、修订或dirty。
    pub fn set_environment(
        &mut self,
        input: &CanvasSceneEnvironment,
    ) -> Result<bool, CanvasRenderError> {
        let validated =
            input
                .validate()
                .map_err(|error| CanvasRenderError::InvalidEnvironment {
                    reason: error.reason(),
                })?;
        if self.scene_snapshot.environment == validated {
            return Ok(false);
        }
        let revision =
            self.scene_revision
                .checked_add(1)
                .ok_or(CanvasRenderError::InvalidEnvironment {
                    reason: "场景输入修订已耗尽",
                })?;
        self.install_environment(validated);
        self.scene_revision = revision;
        self.source_cursor = None;
        Ok(true)
    }

    /// 显式环境增量入口；不通过完整set_scene重新遍历大规模对象。
    pub fn apply_environment_update(
        &mut self,
        update: &CanvasSceneEnvironmentUpdate,
    ) -> Result<bool, CanvasRenderError> {
        self.set_environment(&update.environment)
    }

    /// 调用者已验证所有混合输入，本阶段没有可能失败的分支。
    pub(in crate::canvas_wgpu) fn install_environment(&mut self, input: CanvasSceneEnvironment) {
        self.environment_source_dirty |=
            self.scene_snapshot.environment.asset_key != input.asset_key;
        self.environment_params_dirty |= self.scene_snapshot.environment != input;
        if !self
            .scene_snapshot
            .environment
            .same_baked_environment(&input)
        {
            self.lightmap_source
                .invalidate_cold(self.world_source_active);
        }
        if let (Some(weather), Some(sky)) = (&input.weather, &input.atmosphere) {
            let changed = weather.apply_light(sky, &mut self.scene_snapshot.lights);
            self.lighting_dirty |= changed;
            self.temporal_shading_dirty |= changed;
        }
        self.scene_snapshot.environment = input;
    }
}
