//! 128B独立高光采样ABI；尾链尺度与两槽变换同版，不复制作者图片。
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::textures::{TextureCache, TextureFallback},
};
use std::sync::Arc;
use xor_asset::MaterialSpecularTextures;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene::materials) struct SpecSamplingKey([u32; 32]);
impl SpecSamplingKey {
    pub(in crate::canvas_wgpu::scene::materials) fn resolve(
        textures: &MaterialSpecularTextures,
        future: Option<crate::canvas_wgpu::scene::materials::TextureQualityView<'_>>,
        cache: Option<&TextureCache>,
    ) -> Self {
        let names = [textures.factor.as_deref(), textures.color.as_deref()];
        let fallbacks = [TextureFallback::WhiteLinear, TextureFallback::WhiteSrgb];
        let mut words = [0; 32];
        for i in 0..2 {
            let scale = if let Some(future) = future {
                names[i]
                    .and_then(|n| future.sampling_metadata.get(n))
                    .map(|metadata| metadata.scale)
                    .unwrap_or([1.; 2])
            } else {
                cache.map_or([1.; 2], |c| {
                    c.binding(names[i], fallbacks[i]).sampling_scale
                })
            };
            assert!(scale.into_iter().all(|v| v.is_finite() && v > 0.));
            words[2 * i] = scale[0].to_bits();
            words[2 * i + 1] = scale[1].to_bits();
        }
        words[20] = u32::from(textures.factor.is_some());
        words[21] = u32::from(textures.color.is_some());
        for (i, uv) in textures.coordinates.resolved().into_iter().enumerate() {
            let (s, c) = uv.rotation.sin_cos();
            let linear = [
                c * uv.scale[0],
                -s * uv.scale[1],
                s * uv.scale[0],
                c * uv.scale[1],
            ];
            let f = |v: f32| if v == 0. { 0 } else { v.to_bits() };
            words[4 + i * 8..12 + i * 8].copy_from_slice(&[
                f(linear[0]),
                f(linear[1]),
                uv.offset[0].to_bits(),
                uv.tex_coord,
                f(linear[2]),
                f(linear[3]),
                uv.offset[1].to_bits(),
                0,
            ]);
        }
        for i in 0..2 {
            words[24 + i * 4..28 + i * 4].copy_from_slice(
                &super::super::sampling::source_mips::resolve(
                    names[i],
                    fallbacks[i],
                    future,
                    cache,
                ),
            );
        }
        Self(words)
    }
    pub(in crate::canvas_wgpu::scene::materials) fn signature(self) -> [u32; 32] {
        self.0
    }
}
pub(in crate::canvas_wgpu::scene::materials) struct SpecSamplingOwner {
    pub(in crate::canvas_wgpu::scene::materials) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene::materials) lease: ResourceLease,
    pub(in crate::canvas_wgpu::scene::materials) key: SpecSamplingKey,
}
impl SpecSamplingOwner {
    pub(in crate::canvas_wgpu::scene::materials) fn create(
        device: &wgpu::Device,
        key: SpecSamplingKey,
        lease: ResourceLease,
    ) -> Arc<Self> {
        assert_eq!(lease.bytes(), 128);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor 高光两槽128B"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        buffer
            .slice(..)
            .get_mapped_range_mut()
            .copy_from_slice(bytemuck::cast_slice(&key.0));
        buffer.unmap();
        Arc::new(Self { buffer, lease, key })
    }
}
