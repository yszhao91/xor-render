//! 只有实际/未来owner可产生paired refs；BG缓存快照禁止裸buffer与错lease拼装。
use super::{ShadowUniformLayout, ShadowUniforms};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};

pub(in crate::canvas_wgpu::scene) struct ShadowUniformLayoutRef<'a> {
    pub(super) layout: &'a ShadowUniformLayout,
    pub(super) lease: &'a ResourceLease,
}
impl ShadowUniformLayoutRef<'_> {
    pub(in crate::canvas_wgpu::scene) fn lease(&self) -> &ResourceLease {
        self.lease
    }
    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        self.layout.bytes
    }
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn binding_size(&self) -> u64 {
        self.layout.binding_size()
    }
    pub(in crate::canvas_wgpu::scene) fn stride(&self) -> u64 {
        self.layout.stride
    }
    pub(in crate::canvas_wgpu::scene) fn rows(&self) -> u32 {
        self.layout.rows
    }
}
pub(in crate::canvas_wgpu::scene) struct ShadowUniformRef<'a> {
    pub(super) owner: &'a ShadowUniforms,
    pub(super) offset: u32,
}
impl ShadowUniformRef<'_> {
    pub(in crate::canvas_wgpu::scene) fn buffer(&self) -> &wgpu::Buffer {
        &self.owner.buffer
    }
    pub(in crate::canvas_wgpu::scene) fn lease(&self) -> &ResourceLease {
        &self.owner.lease
    }
    pub(in crate::canvas_wgpu::scene) fn dynamic_offset(&self) -> u32 {
        self.offset
    }
    pub(in crate::canvas_wgpu::scene) fn snapshot(&self) -> ShadowUniformBindingSnapshot {
        ShadowUniformBindingSnapshot {
            owner: self.owner.clone(),
            offset: self.offset,
        }
    }
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct ShadowUniformBindingSnapshot {
    owner: ShadowUniforms,
    offset: u32,
}
impl ShadowUniformBindingSnapshot {
    pub(in crate::canvas_wgpu::scene) fn buffer(&self) -> &wgpu::Buffer {
        &self.owner.buffer
    }
    pub(in crate::canvas_wgpu::scene) fn lease(&self) -> &ResourceLease {
        &self.owner.lease
    }
    pub(in crate::canvas_wgpu::scene) fn dynamic_offset(&self) -> u32 {
        self.offset
    }
    pub(in crate::canvas_wgpu::scene) fn same_resources(&self, other: &Self) -> bool {
        self.offset == other.offset
            && self.owner.buffer == other.owner.buffer
            && self.owner.lease.same_allocation(&other.owner.lease)
    }
    pub(in crate::canvas_wgpu::scene) fn retain_read(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.owner.lease.clone());
    }
}
