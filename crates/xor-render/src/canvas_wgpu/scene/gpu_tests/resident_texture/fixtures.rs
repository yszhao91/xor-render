//! 源RGBA8与独立u128容量公式；与生产容量计划不共用算法。
use super::*;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assets(
    color: [u8; 4],
    revision: u64,
    extent: [u32; 2],
    full: bool,
) -> RenderAssetSnapshot {
    let mut assets = super::super::texture_uploads::assets(color, revision, extent);
    let levels = if full {
        u32::BITS - extent[0].max(extent[1]).leading_zeros()
    } else {
        1
    };
    assets.textures[0].mips = (0..levels)
        .map(|level| {
            let width = (extent[0] >> level).max(1);
            let height = (extent[1] >> level).max(1);
            let rgba = [
                color[0].wrapping_add(level as u8 * 3),
                color[1],
                color[2],
                255 - level as u8 * 7,
            ];
            RenderTextureMip {
                width,
                height,
                rgba8: rgba.repeat((width * height) as usize).into(),
            }
        })
        .collect();
    assets
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn scene() -> CanvasSceneSnapshot {
    super::super::texture_uploads::scene()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn defaults(
) -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let mut scene = scene();
    scene.objects[0].material.inline_textures = Default::default();
    let mut assets = assets([180, 30, 20, 255], 1, [37, 19], false);
    assets.textures.clear();
    (scene, assets)
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn cost(texture: &RenderTextureAsset) -> u64 {
    let bytes: u128 = texture
        .mips
        .iter()
        .map(|mip| u128::from(mip.width) * u128::from(mip.height) * 4)
        .sum();
    u64::try_from(bytes).unwrap()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn padded(texture: &RenderTextureAsset) -> u64 {
    texture
        .mips
        .iter()
        .map(|mip| u64::from((mip.width * 4).div_ceil(256) * 256) * u64::from(mip.height))
        .sum()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn checker() -> Vec<u8> {
    (0..8)
        .flat_map(|y| {
            (0..8).flat_map(move |x| {
                if (x / 2 + y / 2) % 2 == 0 {
                    [218, 74, 218, 255]
                } else {
                    [34, 38, 48, 255]
                }
            })
        })
        .collect()
}
