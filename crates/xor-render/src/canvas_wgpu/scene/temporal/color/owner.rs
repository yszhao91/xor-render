//! 真纹理/View/费用成对；候选提交后不可变，旧host/旧命令持owner时不入附件池。
use super::{bindings::TemporalColorBindingsSnapshot, budget::ColorLayout};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::DeferredStaging};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu::scene::temporal) struct OwnedColorTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}
impl OwnedColorTexture {
    pub(super) fn new(
        device: &wgpu::Device,
        extent: [u32; 2],
        format: wgpu::TextureFormat,
        lease: ResourceLease,
        render_attachment: bool,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor paid TAA surface"),
            size: wgpu::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | if render_attachment {
                    wgpu::TextureUsages::RENDER_ATTACHMENT
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            lease,
        }
    }
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::temporal) struct ColorSnapshot {
    pub surfaces: [OwnedColorTexture; 4],
    pub transport: Option<OwnedColorTexture>,
    /// 只有全部像素由本帧积分得到时才可作为下一次光程来源。
    pub traced: bool,
    pub epoch: u64,
    pub extent: [u32; 2],
}
pub(in crate::canvas_wgpu::scene::temporal) struct ColorCandidate {
    pub bindings: TemporalColorBindingsSnapshot,
    pub staging: Option<DeferredStaging>,
    pub layout: ColorLayout,
    pub resolved: AtomicBool,
    pub copied: bool,
}
