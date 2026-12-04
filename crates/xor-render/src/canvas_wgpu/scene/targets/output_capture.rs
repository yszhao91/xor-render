use super::{AttachmentRole, FrameTargets};
impl FrameTargets {
    pub(in crate::canvas_wgpu::scene) fn linear_hdr_source(
        &self,
    ) -> (
        &wgpu::Texture,
        &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) {
        let owner = &self
            ._owners
            .iter()
            .find(|(r, _)| *r == AttachmentRole::Hdr)
            .expect("当前HDR实际owner")
            .1;
        (owner.texture(), owner.lease())
    }
}
