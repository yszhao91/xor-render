//! 一次实际附件分配的资源与收费始终成对；不能拿raw View证明已经安全退役。
use super::AttachmentKey;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::sync::Arc;

#[derive(Debug)]
pub(in crate::canvas_wgpu) struct AttachmentAllocation {
    pub(super) key: AttachmentKey,
    pub(super) immutable_zero: bool,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    lease: ResourceLease,
}
impl AttachmentAllocation {
    pub(super) fn create(
        device: &wgpu::Device,
        key: AttachmentKey,
        label: &str,
        immutable_zero: bool,
        lease: ResourceLease,
    ) -> Arc<Self> {
        let texture = key.create(device, label);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Arc::new(Self {
            key,
            immutable_zero,
            texture,
            view,
            lease,
        })
    }
    pub(in crate::canvas_wgpu) fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
    pub(in crate::canvas_wgpu) fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
    pub(in crate::canvas_wgpu) fn lease(&self) -> &ResourceLease {
        &self.lease
    }
    pub(in crate::canvas_wgpu) fn key(&self) -> AttachmentKey {
        self.key
    }
    pub(super) fn is_idle(owner: &Arc<Self>) -> bool {
        Arc::strong_count(owner) == 1 && owner.lease.is_exclusively_owned()
    }
}
