//! 色彩只在RGB上转换；加权工作链保存预乘数值，输出仍非预乘。
use super::tables;
use crate::importers::texture_mip::{TextureAlphaFilter as Alpha, TextureMipRecipe as Recipe};
pub(super) fn decode(bytes: [u8; 4], recipe: Recipe, srgb: bool) -> [f64; 4] {
    let alpha = super::mask_area::binary_alpha(bytes, recipe)
        .unwrap_or_else(|| f64::from(bytes[3]) / 255.0);
    let weighted = matches!(
        recipe,
        Recipe::Color {
            alpha: Alpha::StraightWeighted
                | Alpha::CutoffCoverage { .. }
                | Alpha::MaskAreaProbability { .. }
        }
    );
    let mut output = [0.0; 4];
    for (channel, output_channel) in output[..3].iter_mut().enumerate() {
        let value = if srgb {
            tables::decode(bytes[channel])
        } else {
            f64::from(bytes[channel]) / 255.0
        };
        *output_channel = if weighted { value * alpha } else { value };
    }
    output[3] = alpha;
    output
}
pub(super) fn encode(pixel: [f64; 4], recipe: Recipe, srgb: bool) -> [u8; 4] {
    let weighted = matches!(
        recipe,
        Recipe::Color {
            alpha: Alpha::StraightWeighted | Alpha::CutoffCoverage { .. }
        }
    );
    let mut output = [0u8; 4];
    let alpha_byte = linear_byte(pixel[3]);
    for (channel, output_channel) in output[..3].iter_mut().enumerate() {
        let value = if weighted {
            // Coverage可能把小于半码的alpha恢复到可见范围；RGB须从原未量化alpha除回。
            if pixel[3] > 0.0
                && (alpha_byte != 0
                    || matches!(
                        recipe,
                        Recipe::Color {
                            alpha: Alpha::CutoffCoverage { .. }
                        }
                    ))
            {
                pixel[channel] / pixel[3]
            } else {
                0.0
            }
        } else {
            pixel[channel]
        };
        *output_channel = if srgb {
            tables::encode(value)
        } else {
            linear_byte(value)
        };
    }
    output[3] = alpha_byte;
    output
}
pub(super) fn linear_byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8
}
