//! 每renderer固定108槽的实际Sampler缓存；旧BG自行强持句柄，稳定帧不创建。
use super::TextureCache;
use xor_asset::{
    TextureAddressMode as A, TextureMagFilter as Mag, TextureMinFilter as Min,
    TextureSamplerDescriptor as D,
};

pub(super) struct SamplerCache {
    entries: [Option<wgpu::Sampler>; D::COMBINATION_COUNT],
}
impl SamplerCache {
    pub(super) fn seeded(default: &wgpu::Sampler) -> Self {
        let mut entries = core::array::from_fn(|_| None);
        entries[D::default().cache_index()] = Some(default.clone());
        Self { entries }
    }
    fn prepare(&mut self, device: &wgpu::Device, descriptor: D) {
        self.entries[descriptor.cache_index()]
            .get_or_insert_with(|| device.create_sampler(&gpu_descriptor(descriptor)));
    }
    fn get(&self, descriptor: D) -> &wgpu::Sampler {
        self.entries[descriptor.cache_index()]
            .as_ref()
            .expect("冷材质创建前已准备实际Sampler")
    }
}
impl TextureCache {
    pub(in crate::canvas_wgpu::scene) fn prepare_samplers<const N: usize>(
        &mut self,
        device: &wgpu::Device,
        descriptors: [D; N],
    ) {
        for descriptor in descriptors {
            self.samplers.prepare(device, descriptor)
        }
    }
    pub(in crate::canvas_wgpu::scene) fn material_sampler(&self, descriptor: D) -> &wgpu::Sampler {
        self.samplers.get(descriptor)
    }
}

/// 无mip用nearest层过滤和LOD[0,.25]锁level0并保min/mag区分；max0会总选mag。
/// 尾冲突已由纯计划拒绝，不能在此改quality或默默回Full。
pub(super) fn gpu_descriptor(d: D) -> wgpu::SamplerDescriptor<'static> {
    let address = |a| match a {
        A::Repeat => wgpu::AddressMode::Repeat,
        A::ClampToEdge => wgpu::AddressMode::ClampToEdge,
        A::MirrorRepeat => wgpu::AddressMode::MirrorRepeat,
    };
    let (min, mip) = match d.min_filter {
        Min::Nearest | Min::NearestMipmapNearest => {
            (wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest)
        }
        Min::Linear | Min::LinearMipmapNearest => {
            (wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Nearest)
        }
        Min::NearestMipmapLinear => (wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Linear),
        Min::LinearMipmapLinear => (wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear),
    };
    wgpu::SamplerDescriptor {
        label: Some("Xor 每槽固定域材质Sampler"),
        address_mode_u: address(d.wrap_s),
        address_mode_v: address(d.wrap_t),
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: match d.mag_filter {
            Mag::Nearest => wgpu::FilterMode::Nearest,
            Mag::Linear => wgpu::FilterMode::Linear,
        },
        min_filter: min,
        mipmap_filter: mip,
        lod_max_clamp: if d.uses_mipmaps() { 32.0 } else { 0.25 },
        ..Default::default()
    }
}
