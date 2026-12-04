//! 纹理编码与mip质量共用一次资产/上传联合事务及取消恢复入口。
use super::*;
use crate::production::{MaterialTextureEncodingPolicy, MaterialTextureEncodingStatus};

impl WgpuCanvasRenderer {
    /// 只发布请求；actual Device、派生链、合法尾和全部预算在下一帧一起预检。
    pub fn set_material_texture_encoding(&mut self, policy: MaterialTextureEncodingPolicy) -> bool {
        if !self.scene.request_material_texture_encoding(policy) {
            return false;
        }
        self.texture_residency_dirty = true;
        self.scene.invalidate_shadow_texture_state();
        self.texture_residency_error = None;
        true
    }

    /// 只读最近已准入的格式/回退理由；不重扫作者bytes、不轮询或等待GPU。
    pub fn material_texture_encoding_status(&self) -> MaterialTextureEncodingStatus {
        let requested = self.scene.requested_material_texture_encoding();
        let accepted = self.scene.accepted_material_texture_encoding();
        MaterialTextureEncodingStatus {
            requested,
            accepted,
            pending: requested != accepted
                || self.scene.requested_material_texture_residency()
                    != self.scene.accepted_material_texture_residency()
                || self.texture_residency_dirty
                || self.assets_dirty
                || self.upload_pool.scene_recovery_pending(),
            last_error: self.texture_residency_error.clone(),
            decisions: self.scene.material_texture_encoding_decisions(),
        }
    }
}
