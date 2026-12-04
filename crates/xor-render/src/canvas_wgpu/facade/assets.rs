//! 环境源与原有资产域独立分类，更新未选中HDR不装配GPU。
use crate::{
    canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer},
    production::{validate_environment_identities, RenderAssetSnapshot, RenderEnvironmentAsset},
};

impl WgpuCanvasRenderer {
    /// 完整资产入口保持兼容；GPU纯计划负责结构化拒绝无效权威输入。
    pub fn set_assets(&mut self, assets: &RenderAssetSnapshot) -> bool {
        if !self.classify_asset_changes(assets) {
            return false;
        }
        self.asset_snapshot.clone_from(assets);
        true
    }

    /// 已有快照移交；分类不比较或遍历场景对象。
    pub fn replace_assets(&mut self, assets: RenderAssetSnapshot) {
        self.classify_asset_changes(&assets);
        self.asset_snapshot = assets;
    }

    /// 只发布环境源目录；普通材质、实例缓存和灯光dirty保持各自合同。
    pub fn set_environment_assets(
        &mut self,
        assets: Vec<RenderEnvironmentAsset>,
    ) -> Result<bool, CanvasRenderError> {
        validate_environment_identities(&self.asset_snapshot.environments, &assets)
            .map_err(|_| CanvasRenderError::EnvironmentIdentityCollision)?;
        if self.asset_snapshot.environments == assets {
            return Ok(false);
        }
        if let Some(key) = &self.scene_snapshot.environment.asset_key {
            let next = assets.iter().find(|asset| asset.asset_key() == key);
            self.environment_source_dirty |= self.asset_snapshot.environment(key) != next;
        }
        if self.world_source_active {
            self.scene.invalidate_hlod_world_asset_sources();
        } else {
            self.scene.invalidate_hlod_world_sources();
        }
        self.lightmap_source
            .invalidate_cold(self.world_source_active);
        self.asset_snapshot.environments = assets;
        Ok(true)
    }

    fn classify_asset_changes(&mut self, assets: &RenderAssetSnapshot) -> bool {
        let changes = self.asset_snapshot.render_asset_changes(assets);
        if changes.changes_shadow_inputs() {
            self.shadow_asset_revision = self.shadow_asset_revision.wrapping_add(1);
        }
        if changes.changes_shadow_textures() {
            self.shadow_texture_revision = self.shadow_texture_revision.wrapping_add(1);
            self.scene.invalidate_shadow_texture_state();
        }
        changes.mark_pending(&mut self.assets_dirty, &mut self.texture_residency_dirty);
        if let Some(key) = self
            .scene_snapshot
            .environment
            .asset_key
            .as_ref()
            .filter(|_| changes.environments)
        {
            self.environment_source_dirty |=
                self.asset_snapshot.environment(key) != assets.environment(key);
        }
        if !changes.is_empty() {
            self.lightmap_source
                .invalidate_cold(self.world_source_active);
            if self.world_source_active {
                self.scene.invalidate_hlod_world_asset_sources();
            } else {
                self.scene.invalidate_hlod_world_sources();
            }
        }
        !changes.is_empty()
    }
}
