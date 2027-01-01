//! 真提交Prelude只写私有input与Uniform；TAA/Post旧BG持配对owner，不借mutable当前HDR作history。
use super::super::snapshot::OwnedBuffer;
use super::owner::OwnedColorTexture;
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct TemporalColorBindingsSnapshot {
    // 绑定早于新帧图正式发布，必须随候选携带同一计划的云通道状态。
    pub(in crate::canvas_wgpu::scene) clouds: bool,
    pub(in crate::canvas_wgpu::scene) cloud_slot: u32,
    pub(super) inputs: [OwnedColorTexture; 4],
    pub(super) output: OwnedColorTexture,
    pub(super) transport: Option<[OwnedColorTexture; 2]>,
    pub(super) uniform: OwnedBuffer,
    pub(super) stride: u64,
}
impl TemporalColorBindingsSnapshot {
    pub(in crate::canvas_wgpu::scene) fn color_input(
        &self,
    ) -> (&wgpu::Texture, &wgpu::TextureView) {
        pair(&self.inputs[0])
    }
    pub(in crate::canvas_wgpu::scene) fn depth_input(
        &self,
    ) -> (&wgpu::Texture, &wgpu::TextureView) {
        pair(&self.inputs[1])
    }
    pub(in crate::canvas_wgpu::scene) fn id_input(&self) -> (&wgpu::Texture, &wgpu::TextureView) {
        pair(&self.inputs[2])
    }
    /// 上一真正提交帧的实际覆盖；移动透明/工具后须拒绝旧HDR，不能只查当前覆盖。
    pub(in crate::canvas_wgpu::scene) fn reactive_input(
        &self,
    ) -> (&wgpu::Texture, &wgpu::TextureView) {
        pair(&self.inputs[3])
    }
    pub(in crate::canvas_wgpu::scene) fn previous_cloud(&self) -> Option<&wgpu::TextureView> {
        self.transport.as_ref().map(|v| &v[0].view)
    }
    /// 未开启跨帧重建时，沿用本帧 TAA 输出的临时空间。
    pub(in crate::canvas_wgpu::scene) fn cloud_target(
        &self,
    ) -> (
        &wgpu::TextureView,
        &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) {
        let target = self.transport.as_ref().map_or(&self.output, |v| &v[1]);
        (&target.view, &target.lease)
    }
    pub(in crate::canvas_wgpu::scene) fn candidate_color(
        &self,
    ) -> (&wgpu::Texture, &wgpu::TextureView) {
        pair(&self.output)
    }
    pub(in crate::canvas_wgpu::scene) fn candidate_color_source(
        &self,
    ) -> (
        &wgpu::Texture,
        &crate::canvas_wgpu::resource_budget::ResourceLease,
    ) {
        (&self.output.texture, &self.output.lease)
    }
    pub(in crate::canvas_wgpu::scene) fn late_uniform(&self) -> &wgpu::Buffer {
        &self.uniform.buffer
    }
    pub(in crate::canvas_wgpu::scene) fn view_offset(&self, slot: u32) -> u32 {
        assert!(slot < 16, "TAA view来自同次已准入FrameViewsPlan");
        (u64::from(slot) * self.stride) as u32
    }
    /// input、color输出与late Uniform都沿原target ledger，绑定不能提前退费。
    pub(in crate::canvas_wgpu::scene) fn retain_read(&self, uploads: &mut FrameUploads<'_>) {
        for owner in self.inputs.iter().chain(self.transport.iter().flatten()) {
            uploads.retain_frame_resource(owner.lease.clone());
        }
        uploads.retain_frame_resource(self.output.lease.clone());
        uploads.retain_frame_resource(self.uniform.lease.clone());
    }
}
fn pair(owner: &OwnedColorTexture) -> (&wgpu::Texture, &wgpu::TextureView) {
    (&owner.texture, &owner.view)
}
