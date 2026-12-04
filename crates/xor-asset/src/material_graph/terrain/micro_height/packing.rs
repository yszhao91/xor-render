//! 只改ARM.a，RGB与原九PBR源的缩放/边框结果逐bit保持一致。
use super::super::TerrainMaterialRecipe;
use image::{
    imageops::{resize, FilterType},
    DynamicImage, ImageBuffer, Luma, RgbaImage,
};
use xor_base::{XorError, XorResult};

pub(super) fn apply_layer(
    recipe: &TerrainMaterialRecipe,
    atlas: &mut RgbaImage,
    layer: usize,
    source: DynamicImage,
) -> XorResult<()> {
    if layer > 2 || atlas.dimensions() != (recipe.tile_size * 2, recipe.tile_size * 2) {
        return Err(XorError::message("微高度写入必须使用正式三层ARM atlas"));
    }
    // 直接将明确无符号样本转为线性float；不走颜色Luma转换、ICC或sRGB路径。
    let normalized: ImageBuffer<Luma<f32>, Vec<f32>> = match &source {
        DynamicImage::ImageLuma8(image) => {
            ImageBuffer::from_fn(image.width(), image.height(), |x, y| {
                Luma([f32::from(image.get_pixel(x, y)[0]) / 255.])
            })
        }
        DynamicImage::ImageLuma16(image) => {
            ImageBuffer::from_fn(image.width(), image.height(), |x, y| {
                Luma([f32::from(image.get_pixel(x, y)[0]) / 65535.])
            })
        }
        _ => return Err(XorError::message("微高度只接受明确8/16bit灰度源")),
    };
    drop(source);
    let interior = recipe.tile_size - 2 * recipe.gutter;
    let scaled = resize(&normalized, interior, interior, FilterType::Triangle);
    drop(normalized);
    let tiles: &[usize] = if layer == 2 {
        &[2, 3]
    } else {
        std::slice::from_ref(&layer)
    };
    for &tile in tiles {
        for y in 0..recipe.tile_size {
            for x in 0..recipe.tile_size {
                let sx = (x + interior - recipe.gutter) % interior;
                let sy = (y + interior - recipe.gutter) % interior;
                let height = scaled.get_pixel(sx, sy)[0].clamp(0., 1.);
                atlas.get_pixel_mut(
                    (tile as u32 % 2) * recipe.tile_size + x,
                    (tile as u32 / 2) * recipe.tile_size + y,
                )[3] = (height * 255.).round() as u8;
            }
        }
    }
    Ok(())
}
