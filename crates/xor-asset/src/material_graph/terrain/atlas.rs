//! 有界原源atlas生成：每层环绕复制边框，第四格复制岩石，不混用sRGB/线性角色。
use super::TerrainMaterialRecipe;
use image::{
    imageops::{resize, FilterType},
    Rgba, RgbaImage,
};
use xor_base::{XorError, XorResult};

/// 三个生成源仍按原基础PBR纹理用途分别Cook，不产生自定义GPU绑定。
pub struct TerrainMaterialAtlases {
    pub base_color: RgbaImage,
    pub normal: RgbaImage,
    pub arm: RgbaImage,
}
/// sources[layer][base/normal/ARM]；调用者解析原稳定源键并保留配方依赖证明。
pub fn build_terrain_atlases(
    recipe: &TerrainMaterialRecipe,
    sources: [[&RgbaImage; 3]; 3],
) -> XorResult<TerrainMaterialAtlases> {
    if recipe.micro_height.is_some() {
        return Err(XorError::message(
            "V2 atlas必须提供三张明确灰度源，不能沿V1入口省略微高度",
        ));
    }
    build_pbr_atlases(recipe, sources)
}

/// V2冷入口先复用原九源结果，再只填ARM.a；不另写一套PBR缩放算法。
pub(super) fn build_pbr_atlases(
    recipe: &TerrainMaterialRecipe,
    sources: [[&RgbaImage; 3]; 3],
) -> XorResult<TerrainMaterialAtlases> {
    recipe.validate()?;
    if sources.iter().flatten().any(|image| {
        image.width() == 0 || image.height() == 0 || image.width() > 4096 || image.height() > 4096
    }) {
        return Err(XorError::message("地表源图像尺寸无效或超出4096有界入口"));
    }
    let bytes = sources
        .iter()
        .flatten()
        .map(|i| u64::from(i.width()) * u64::from(i.height()) * 4)
        .sum::<u64>();
    if bytes > 256 << 20 {
        return Err(XorError::message("地表九源联合RGBA容量超过256MiB"));
    }
    let size = recipe.tile_size;
    let interior = size - 2 * recipe.gutter;
    let mut atlases = std::array::from_fn::<_, 3, _>(|_| RgbaImage::new(size * 2, size * 2));
    for (role, atlas) in atlases.iter_mut().enumerate() {
        for tile in 0..4 {
            let mut source = if role == 0 {
                resize_color(sources[tile.min(2)][role], interior)
            } else {
                resize(
                    sources[tile.min(2)][role],
                    interior,
                    interior,
                    FilterType::Triangle,
                )
            };
            if role == 1 {
                for pixel in source.pixels_mut() {
                    normalize(pixel);
                }
            }
            for y in 0..size {
                for x in 0..size {
                    let sx = (x + interior - recipe.gutter) % interior;
                    let sy = (y + interior - recipe.gutter) % interior;
                    atlas.put_pixel(
                        (tile as u32 % 2) * size + x,
                        (tile as u32 / 2) * size + y,
                        *source.get_pixel(sx, sy),
                    );
                }
            }
        }
    }
    let [base_color, normal, arm] = atlases;
    Ok(TerrainMaterialAtlases {
        base_color,
        normal,
        arm,
    })
}
fn resize_color(source: &RgbaImage, size: u32) -> RgbaImage {
    // 颜色先转线性再缩放；Normal/ARM保持数据角色，不误做sRGB混合。
    let linear = image::Rgba32FImage::from_fn(source.width(), source.height(), |x, y| {
        let p = source.get_pixel(x, y);
        Rgba([
            to_linear(p[0]),
            to_linear(p[1]),
            to_linear(p[2]),
            p[3] as f32 / 255.,
        ])
    });
    let scaled = resize(&linear, size, size, FilterType::Triangle);
    RgbaImage::from_fn(size, size, |x, y| {
        let p = scaled.get_pixel(x, y);
        Rgba([
            to_srgb(p[0]),
            to_srgb(p[1]),
            to_srgb(p[2]),
            (p[3] * 255.).round() as u8,
        ])
    })
}
fn to_linear(v: u8) -> f32 {
    let v = v as f32 / 255.;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn to_srgb(v: f32) -> u8 {
    let v = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (v * 255.).round().clamp(0., 255.) as u8
}
fn normalize(pixel: &mut Rgba<u8>) {
    let mut n = [
        pixel[0] as f32 / 127.5 - 1.,
        pixel[1] as f32 / 127.5 - 1.,
        pixel[2] as f32 / 127.5 - 1.,
    ];
    let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length > 0.000001 {
        n.iter_mut().for_each(|v| *v /= length);
    } else {
        n = [0., 0., 1.];
    }
    for i in 0..3 {
        pixel[i] = ((n[i] * 0.5 + 0.5) * 255.).round() as u8;
    }
    pixel[3] = 255;
}
