//! 帧附件的实际分配与计费凭证；描述计划和创建分别归属独立子模块。
#[cfg(test)]
mod aa_tests;
mod admission;
mod allocation;
mod auxiliary;
#[cfg(test)]
mod auxiliary_tests;
mod glass;
mod key;
mod msaa;
#[cfg(test)]
mod msaa_tests;
#[cfg(test)]
mod observation;
mod output_capture;
mod owner;
mod plan;
mod pool;
mod reactive;
mod requests;
mod screen_ao;
#[cfg(test)]
mod temporal_tests;
#[cfg(test)]
mod tests;

use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
pub(in crate::canvas_wgpu) use admission::{AdmittedTargetAllocations, PendingTargetAllocations};
pub(in crate::canvas_wgpu) use auxiliary::{AuxiliaryTargets, AuxiliaryViews};
pub(in crate::canvas_wgpu) use key::AttachmentKey;
pub(in crate::canvas_wgpu) use owner::AttachmentAllocation;
pub(in crate::canvas_wgpu) use plan::FrameTargetLayout;
pub(in crate::canvas_wgpu) use pool::{AttachmentPool, AttachmentPoolSnapshot};
pub(in crate::canvas_wgpu) use requests::AttachmentRequest;
pub(in crate::canvas_wgpu) use requests::AttachmentRole;
use std::sync::Arc;

pub(super) const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// 非sRGB纹理view使硬件双线性直接在感知编码上插值。
pub(super) const PERCEPTUAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) struct FrameTargets {
    pub(super) hdr: wgpu::TextureView,
    /// 仅4×实际分配；后处理永远绑定上面的单采样解析颜色。
    hdr_msaa: Option<wgpu::TextureView>,
    pub(super) depth: wgpu::TextureView,
    pub(super) bloom_a: wgpu::TextureView,
    pub(super) bloom_b: wgpu::TextureView,
    pub(super) perceptual: Option<wgpu::TextureView>,
    // View/Texture先释放，再释放收费凭证；缓存绑定及编码读者另持同一凭证别名。
    _owners: Vec<(AttachmentRole, Arc<AttachmentAllocation>)>,
    leases: Vec<ResourceLease>,
    pub(in crate::canvas_wgpu) auxiliary: Option<AuxiliaryTargets>,
    reactive: Option<reactive::ReactiveTargets>,
    screen_ao: Option<screen_ao::ScreenAoTargets>,
    pub(super) width: u32,
    pub(super) height: u32,
    bloom_enabled: bool,
    spatial_aa_bytes: u64,
    scene_sample_count: u32,
    msaa_color_bytes: u64,
    depth_bytes: u64,
}

impl FrameTargets {
    /// 仅匹配主图实际描述；resize不再连带更换独立阴影。
    pub(super) fn matches(
        &self,
        width: u32,
        height: u32,
        bloom: bool,
        spatial_aa: bool,
        scene_sample_count: u32,
    ) -> bool {
        self.width == width
            && self.height == height
            && self.bloom_enabled == bloom
            && (self.spatial_aa_bytes != 0) == spatial_aa
            && self.scene_sample_count == scene_sample_count
    }

    /// 每实际Texture计一次；描述字节不同于驱动分配或物理显存。
    pub(super) fn logical_bytes(&self) -> u64 {
        self.leases.iter().map(ResourceLease::bytes).sum()
    }

    pub(super) fn resource_count(&self) -> u32 {
        self.leases.len() as u32
    }

    pub(super) fn spatial_aa_capacity_bytes(&self) -> u64 {
        self.spatial_aa_bytes
    }

    /// 关闭Bloom时两个绑定槽共享同一张有限零值HDR纹理。
    pub(super) fn bloom_fallback_shared(&self) -> bool {
        !self.bloom_enabled
    }

    /// 缓存BindGroup须携引用依赖，不能只保留raw View后提前退费。
    pub(super) fn resource_leases(&self) -> &[ResourceLease] {
        &self.leases
    }

    /// 当前真实编码帧的读/写依赖；与其它域同数值id仍按allocation身份去重。
    pub(super) fn retain_resources(&self, uploads: &mut FrameUploads<'_>) {
        for lease in &self.leases {
            uploads.retain_frame_resource(lease.clone());
        }
    }

    /// 既有图像probe只复用附件装配；其替换view行为不证明生产预算合同。
    #[cfg(test)]
    pub(super) fn new_probe_targets(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let layout = FrameTargetLayout::new(&device.limits(), [width, height], true)
            .expect("参考附件尺寸须满足设备描述合同");
        let budget =
            crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(u64::MAX, 0).0;
        let reservation = budget
            .reserve(layout.logical_bytes())
            .expect("参考附件使用独立临时逻辑预算");
        Self::new(device, layout, reservation)
    }
}
