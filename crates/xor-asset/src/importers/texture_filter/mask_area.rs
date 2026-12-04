//! 面积概率源与预乘颜色：cutoff/factor只在原RGBA8二值化时执行一次。
use crate::{TextureAlphaFilter as Alpha, TextureMipRecipe as Recipe};
pub(super) fn is_probability(recipe: Recipe) -> bool {
    matches!(
        recipe,
        Recipe::Color {
            alpha: Alpha::MaskAreaProbability { .. }
        }
    )
}
pub(super) fn binary_alpha(bytes: [u8; 4], recipe: Recipe) -> Option<f64> {
    let Recipe::Color {
        alpha:
            Alpha::MaskAreaProbability {
                cutoff_bits,
                alpha_factor_bits,
            },
    } = recipe
    else {
        return None;
    };
    let passed = (f32::from(bytes[3]) / 255.) * f32::from_bits(alpha_factor_bits)
        >= f32::from_bits(cutoff_bits);
    Some(f64::from(u8::from(passed)))
}
