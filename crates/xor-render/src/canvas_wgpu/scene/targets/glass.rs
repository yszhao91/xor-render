//! 只借真实同版主附件owner，不能从相似View重造源身份。
use super::{AttachmentAllocation, AttachmentRole, FrameTargets};
impl FrameTargets {
    pub(in crate::canvas_wgpu::scene) fn glass_source(
        &self,
        role: AttachmentRole,
    ) -> &AttachmentAllocation {
        self._owners
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, v)| v.as_ref())
            .expect("真实主附件已准入")
    }
}
