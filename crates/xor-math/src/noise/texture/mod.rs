//! RCMG Perlin fBm灰度纹理生成的Xor兼容入口。

#[cfg(test)]
mod tests;

pub use rcmg_game::noise_texture::{
    NoiseTexture, NoiseTextureError, NoiseTextureLimits, PerlinNoiseTextureOptions,
    generate_perlin_noise_texture,
};
