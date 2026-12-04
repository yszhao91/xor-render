//! 当前编码帧独占previous-input与Uniform；持旧BG也必须保留同版票据。
use super::snapshot::OwnedBuffer;
use crate::canvas_wgpu::uploads::FrameUploads;

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene) struct TemporalBindingsSnapshot {
    pub(super) previous: OwnedBuffer,
    pub(super) uniform: OwnedBuffer,
    pub(super) stride: u64,
    pub(super) sources: u32,
}
impl TemporalBindingsSnapshot {
    pub(in crate::canvas_wgpu::scene) fn previous_input(&self) -> &wgpu::Buffer {
        &self.previous.buffer
    }
    pub(in crate::canvas_wgpu::scene) fn view_uniform(&self) -> &wgpu::Buffer {
        &self.uniform.buffer
    }
    pub(in crate::canvas_wgpu::scene) fn view_offset(&self, slot: u32) -> u32 {
        assert!(slot < 16, "运动view必须来自已准入FrameViewsPlan");
        (u64::from(slot) * self.stride) as u32
    }
    pub(in crate::canvas_wgpu::scene) fn source_count(&self) -> u32 {
        self.sources
    }
    pub(in crate::canvas_wgpu::scene) fn retain_read(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.previous.lease.clone());
        uploads.retain_frame_resource(self.uniform.lease.clone());
    }
}
