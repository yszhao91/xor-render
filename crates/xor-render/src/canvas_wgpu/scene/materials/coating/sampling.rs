//! 176B独立涂层采样ABI；只对真实活跃层创建，双统计与实际normal同源。
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::textures::{TextureCache, TextureFallback},
};
use std::sync::Arc;
use xor_asset::MaterialClearcoatTextures;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene::materials) struct CoatSamplingKey([u32; 44]);
impl CoatSamplingKey {
    pub(in crate::canvas_wgpu::scene::materials) fn resolve(
        textures: &MaterialClearcoatTextures,
        future: Option<crate::canvas_wgpu::scene::materials::TextureQualityView<'_>>,
        cache: Option<&TextureCache>,
        derivative: bool,
        flags: u32,
    ) -> Self {
        assert!(flags & !15 == 0 && flags & 6 != 6 && (flags == 0 || flags & 1 != 0));
        let names = [
            textures.factor.as_deref(),
            textures.roughness.as_deref(),
            textures.normal.as_deref(),
        ];
        let fallbacks = [
            TextureFallback::WhiteLinear,
            TextureFallback::WhiteLinear,
            TextureFallback::FlatNormal,
        ];
        let mut words = [0; 44];
        for i in 0..3 {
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
        words[6] = flags;
        for (i, uv) in textures.coordinates.resolved().into_iter().enumerate() {
            let (s, c) = uv.rotation.sin_cos();
            let linear = [
                c * uv.scale[0],
                -s * uv.scale[1],
                s * uv.scale[0],
                c * uv.scale[1],
            ];
            let f = |v: f32| if v == 0. { 0 } else { v.to_bits() };
            words[8 + i * 8..16 + i * 8].copy_from_slice(&[
                f(linear[0]),
                f(linear[1]),
                uv.offset[0].to_bits(),
                uv.tex_coord,
                f(linear[2]),
                f(linear[3]),
                uv.offset[1].to_bits(),
                u32::from(i == 2 && (derivative || linear != [1., 0., 0., 1.])),
            ]);
        }
        for i in 0..3 {
            words[32 + i * 4..36 + i * 4].copy_from_slice(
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
    pub(in crate::canvas_wgpu::scene::materials) fn signature(self) -> [u32; 44] {
        self.0
    }
}
pub(in crate::canvas_wgpu::scene::materials) struct CoatSamplingOwner {
    pub(in crate::canvas_wgpu::scene::materials) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene::materials) lease: ResourceLease,
    pub(in crate::canvas_wgpu::scene::materials) key: CoatSamplingKey,
}
impl CoatSamplingOwner {
    pub(in crate::canvas_wgpu::scene::materials) fn create(
        device: &wgpu::Device,
        key: CoatSamplingKey,
        lease: ResourceLease,
    ) -> Arc<Self> {
        assert_eq!(lease.bytes(), 176);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor 涂层三槽176B"),
            size: 176,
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
