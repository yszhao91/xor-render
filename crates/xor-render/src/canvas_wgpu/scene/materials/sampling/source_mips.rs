//! 冷绑定统一解析实际来源mip域；未来计划永不回借旧缓存。
use crate::canvas_wgpu::scene::{
    materials::TextureQualityView,
    textures::{TextureCache, TextureFallback},
};
pub(in crate::canvas_wgpu::scene::materials) fn resolve(
    name: Option<&str>,
    texture_fallback: TextureFallback,
    future: Option<TextureQualityView<'_>>,
    cache: Option<&TextureCache>,
) -> [u32; 4] {
    let fallback = || {
        if name.is_some() {
            [8, 8, 1, 0]
        } else {
            [1, 1, 1, 0]
        }
    };
    if let Some(future) = future {
        name.and_then(|n| future.sampling_metadata.get(n))
            .map(|v| v.source_mips)
            .unwrap_or_else(fallback)
    } else {
        cache.map_or_else(fallback, |c| c.binding(name, texture_fallback).source_mips)
    }
}
