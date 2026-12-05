//! 完整view身份与实际allocation票据配对；布局key不靠裸地址或短hash。
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum ShadowFamilyKey {
    Legacy,
    InheritedSlot(u32),
    View(Arc<str>),
    Disabled,
}

/// 图缓存持有同一票据；实际Texture的创建/缓存/命令owner另持同票据。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct ShadowFamilyLayout {
    pub key: ShadowFamilyKey,
    pub resolution: u32,
    pub logical_bytes: u64,
    pub cascade_count: u32,
    pub lease: ResourceLease,
}
impl PartialEq for ShadowFamilyLayout {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.resolution == other.resolution
            && self.logical_bytes == other.logical_bytes
            && self.cascade_count == other.cascade_count
            && self.lease.same_allocation(&other.lease)
    }
}
impl Eq for ShadowFamilyLayout {}

/// 真实光栅消费者只能取得paired view/lease，不能另拼错误allocation。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct ShadowFamilyRef<'a> {
    pub view: &'a wgpu::TextureView,
    pub lease: &'a ResourceLease,
    pub representative_view: u32,
    pub resolution: u32,
    pub family_slot: u32,
    pub cascade_count: u32,
    pub(in crate::canvas_wgpu::scene) layer_views: &'a [wgpu::TextureView],
}
impl ShadowFamilyRef<'_> {
    pub(in crate::canvas_wgpu) fn retain(&self, uploads: &mut FrameUploads<'_>) {
        uploads.retain_frame_resource(self.lease.clone());
    }
}

#[derive(Debug)]
pub(super) struct ShadowAllocation {
    pub(super) view: wgpu::TextureView,
    pub(super) layer_views: Vec<wgpu::TextureView>,
    // 实际GPU强owner先释放，最后收费凭证再退款。
    pub(super) _texture: wgpu::Texture,
    pub(super) lease: ResourceLease,
}
#[derive(Debug)]
pub(super) struct ActiveFamily {
    pub(super) owner: Arc<ShadowAllocation>,
    pub(super) representative_view: u32,
}

/// 数学计划只借真实族mapping，不含GPU矩阵或另一份相机身份。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct ShadowFamilyRoute {
    pub(in crate::canvas_wgpu::scene) family_slot: u32,
    pub(in crate::canvas_wgpu::scene) representative_view: u32,
    pub(in crate::canvas_wgpu::scene) cascade_count: u32,
    pub(in crate::canvas_wgpu::scene) resolution: u32,
}
