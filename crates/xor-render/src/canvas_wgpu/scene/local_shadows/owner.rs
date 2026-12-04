//! 全体实际句柄与原Target票据配对；旧BG/encoded读者延长owner寿命。
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct LocalShadowOwner {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    pub(super) layers: Vec<wgpu::TextureView>,
    pub(super) lookup: wgpu::Buffer,
    pub(super) raster: wgpu::Buffer,
    pub(super) raster_binding: wgpu::BindGroup,
    pub(super) lookup_stride: u64,
    pub(super) raster_stride: u64,
    pub(super) resolution: u32,
    pub(super) face_count: u32,
    pub(super) leases: [ResourceLease; 3],
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct LocalShadowLightingSnapshot {
    pub(super) owner: Arc<LocalShadowOwner>,
}
impl LocalShadowLightingSnapshot {
    pub(in crate::canvas_wgpu::scene) fn view(&self) -> &wgpu::TextureView {
        &self.owner.view
    }
    pub(in crate::canvas_wgpu::scene) fn lookup_buffer(&self) -> &wgpu::Buffer {
        &self.owner.lookup
    }
    pub(in crate::canvas_wgpu::scene) fn dynamic_offset(&self, slot: u32) -> u32 {
        assert!(slot < 16);
        (u64::from(slot) * self.owner.lookup_stride) as u32
    }
    pub(in crate::canvas_wgpu::scene) fn same_resources(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
    }
    pub(in crate::canvas_wgpu::scene) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for lease in self.resource_leases() {
            uploads.retain_frame_resource(lease);
        }
    }
    pub(in crate::canvas_wgpu::scene) fn resource_leases(&self) -> [ResourceLease; 2] {
        std::array::from_fn(|i| self.owner.leases[i].clone())
    }
    pub(super) fn new(owner: Arc<LocalShadowOwner>) -> Self {
        Self { owner }
    }
}
