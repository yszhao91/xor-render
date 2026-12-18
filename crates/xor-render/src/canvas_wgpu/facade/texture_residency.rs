//! 显式纹理质量请求入口；排队、编码准入与GPU完成是不同状态。
use super::*;
use crate::production::{MaterialTextureResidencyPolicy, MaterialTextureResidencyStatus};

impl WgpuCanvasRenderer {
    /// 排队请求；true只表示请求改变，实际资产/资源联合准入在下一编码帧完成。
    /// 请求失败保持原实际资源，可在预算/素材修复后重试或请求恢复旧政策。
    pub fn set_material_texture_residency(
        &mut self,
        policy: MaterialTextureResidencyPolicy,
    ) -> Result<bool, CanvasRenderError> {
        policy
            .validate()
            .map_err(|reason| CanvasRenderError::InvalidTextureResidency {
                texture_key: String::new(),
                reason,
            })?;
        let config = self.scene.effect_config();
        config
            .material_texture_streaming
            .validate_for_policy(
                policy,
                config.resident_texture_budget_bytes,
                config.upload_staging_budget_bytes,
            )
            .map_err(|error| CanvasRenderError::InvalidTextureResidency {
                texture_key: String::new(),
                reason: error.reason,
            })?;
        if !self.scene.request_material_texture_residency(policy) {
            return Ok(false);
        }
        self.texture_residency_dirty = true;
        self.scene.invalidate_shadow_texture_state();
        self.texture_residency_error = None;
        Ok(true)
    }

    /// 查询当前请求与最近已准入编码版本；不轮询设备、不等待、不改变上传日志。
    pub fn material_texture_residency_status(&self) -> MaterialTextureResidencyStatus {
        let requested = self.scene.requested_material_texture_residency();
        let accepted = self.scene.accepted_material_texture_residency();
        MaterialTextureResidencyStatus {
            requested,
            accepted,
            pending: requested != accepted
                || self.scene.requested_material_texture_encoding()
                    != self.scene.accepted_material_texture_encoding()
                || self.texture_residency_dirty
                || self.assets_dirty
                || self.upload_pool.scene_recovery_pending()
                || self.scene.texture_streaming_pending(),
            last_error: self.texture_residency_error.clone(),
        }
    }

    pub(in crate::canvas_wgpu) fn record_texture_residency_result(
        &mut self,
        result: &Result<(), CanvasRenderError>,
    ) {
        match result {
            Ok(()) => self.texture_residency_error = None,
            // CPU 候选尚未发布时没有执行纹理准入。保持原错误与请求状态，
            // 避免把正常等待记成纹理拒绝，或覆盖上一次真实的失败原因。
            Err(CanvasRenderError::ScenePreparationPending) => {}
            Err(error) if self.material_texture_residency_status().pending => {
                self.texture_residency_error = Some(error.to_string());
            }
            Err(_) => {}
        }
    }
}
