//! 每plane的Texture/View与唯一原texture预算票据成对；BG/旧帧只克隆同票据。
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::production::MaterialGraphNormalMoment;
use std::{collections::HashMap, sync::Arc};
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene::textures) struct MomentRevision {
    pub descriptor: MaterialGraphNormalMoment,
    pub flags: u32,
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::textures) struct MomentTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub lease: ResourceLease,
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene::textures) struct MomentPair {
    pub planes: [MomentTexture; 2],
    pub revision: Option<MomentRevision>,
}
#[derive(Default)]
pub(in crate::canvas_wgpu::scene::textures) struct MomentCache {
    pub enabled: bool,
    pub bank: Option<MomentPair>,
    pub pairs: HashMap<String, MomentPair>,
    pub directory: Arc<[MaterialGraphNormalMoment]>,
}
impl MomentTexture {
    pub(in crate::canvas_wgpu::scene::textures) fn create(
        device: &wgpu::Device,
        extent: [u32; 2],
        mips: u32,
        lease: ResourceLease,
    ) -> Self {
        let expected = (0..mips)
            .try_fold(0u64, |total, level| {
                let w = u64::from(extent[0].checked_shr(level)?.max(1));
                let h = u64::from(extent[1].checked_shr(level)?.max(1));
                total.checked_add(w.checked_mul(h)?.checked_mul(8)?)
            })
            .expect("实际统计descriptor已纯计划校验");
        assert_eq!(lease.bytes(), expected, "不能把任意票据拼装到统计Texture");
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        #[cfg(test)]
        let usage = usage | wgpu::TextureUsages::COPY_SRC;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Xor normal moment RGBA16F paired plane"),
            size: wgpu::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage,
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
