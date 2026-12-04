//! 稳定随机过程采样与噪声纹理数据生成。
mod texture;

pub use texture::{
    NoiseTexture, NoiseTextureError, NoiseTextureLimits, PerlinNoiseTextureOptions,
    generate_perlin_noise_texture,
};
