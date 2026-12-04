//! 不可变fallback仅初始化一次；后续资产更新全部走帧encoder上传日志。
use super::{TextureCache, cache::Revision, resident::ResidentTextureLayout};
use crate::canvas_wgpu::resource_budget::ResourceLease;
use std::collections::HashMap;

impl TextureCache {
    /// 四分配已经与新增资产一起准入；固定Queue初始化在取消后仍有效。
    pub(in crate::canvas_wgpu::scene) fn new_admitted(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        leases: [ResourceLease; 4],
    ) -> Self {
        let [
            white_srgb_lease,
            white_linear_lease,
            normal_lease,
            missing_lease,
        ] = leases;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Xor production material sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let solid = |label: &str, rgba: &[u8], srgb: bool, lease: ResourceLease| {
            let format = if srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            };
            let layout = ResidentTextureLayout::new(&device.limits(), [1, 1], 1, format)
                .expect("bank尺寸与格式已经纯计划校验");
            let texture =
                super::allocation::create(device, label, layout, Revision::fallback(layout), lease);
            write_initial(queue, &texture.texture, rgba, [1, 1]);
            texture
        };
        let white_srgb = solid("Xor white sRGB texture", &[255; 4], true, white_srgb_lease);
        let white_linear = solid(
            "Xor white linear texture",
            &[255; 4],
            false,
            white_linear_lease,
        );
        let flat_normal = solid(
            "Xor flat normal texture",
            &[128, 128, 255, 255],
            false,
            normal_lease,
        );
        let mut pixels = Vec::with_capacity(8 * 8 * 4);
        for y in 0..8 {
            for x in 0..8 {
                pixels.extend_from_slice(if (x / 2 + y / 2) % 2 == 0 {
                    &[218, 74, 218, 255]
                } else {
                    &[34, 38, 48, 255]
                });
            }
        }
        let layout = ResidentTextureLayout::new(
            &device.limits(),
            [8, 8],
            1,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        )
        .expect("bank尺寸与格式已经纯计划校验");
        let missing = super::allocation::create(
            device,
            "Xor missing material texture",
            layout,
            Revision::fallback(layout),
            missing_lease,
        );
        write_initial(queue, &missing.texture, &pixels, [8, 8]);
        let mut cache = Self {
            physical_graph: Default::default(),
            textures: HashMap::new(),
            streaming: Default::default(),
            normal_moments: Default::default(),
            lightmaps: Default::default(),
            white_srgb,
            white_linear,
            flat_normal,
            missing,
            samplers: super::samplers::SamplerCache::seeded(&sampler),
            #[cfg(test)]
            sampler,
            rejected_assets: 0,
            stats: Default::default(),
            residency_directory: Default::default(),
            encoding_decisions: Default::default(),
        };
        cache.refresh_stats();
        cache
    }
}

fn write_initial(queue: &wgpu::Queue, texture: &wgpu::Texture, data: &[u8], extent: [u32; 2]) {
    let [width, height] = extent;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        // Queue初始化允许紧密行；asset encoder Copy另有256B行对齐合同。
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}
