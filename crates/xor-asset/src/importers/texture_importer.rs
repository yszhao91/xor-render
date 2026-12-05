//! 常见图片到可校验生产纹理载荷的导入器。

use std::path::Path;

use super::normal_moments::TextureNormalStatistics;
use super::texture_bc7::Bc7Encoder;
use super::texture_mip::{TextureMipBuildLimits, TextureMipRecipe};
use std::sync::Arc;
use xor_base::XorResult;
mod adapter;
mod artifact;
mod borrowed;
mod encoding;
mod images;
mod normalize;
mod quality;
mod roles;
mod settings;
mod source_reader;

use crate::import_pipeline::ImportOptions;
use crate::importers::texture_payload::TexturePayload;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    Rgba8,
    Rgb8,
    Rgba16,
    Rgba32F,
    Bc1,
    Bc3,
    Bc7,
}

#[derive(Debug, Clone)]
pub struct TextureImportSettings {
    pub format: TextureFormat,
    pub generate_mipmaps: bool,
    pub srgb: bool,
    pub max_size: u32,
    pub compression_quality: u8,
    /// 缺省保留原字节Lanczos，显式新配方才过滤颜色/数据/法线。
    pub mip_recipe: TextureMipRecipe,
    /// 显式原源法线统计侧载；默认关闭，不从旧mip伪恢复。
    pub normal_statistics: TextureNormalStatistics,
}

impl Default for TextureImportSettings {
    fn default() -> Self {
        Self {
            format: TextureFormat::Rgba8,
            generate_mipmaps: true,
            srgb: true,
            max_size: 0,
            compression_quality: 80,
            mip_recipe: TextureMipRecipe::LegacyBytes,
            normal_statistics: TextureNormalStatistics::Disabled,
        }
    }
}

#[derive(Clone)]
pub struct TextureImporter {
    default_settings: TextureImportSettings,
    bc7_encoder: Option<Arc<dyn Bc7Encoder>>,
    mip_build_limits: TextureMipBuildLimits,
}

impl TextureImporter {
    pub fn new() -> Self {
        Self {
            default_settings: TextureImportSettings::default(),
            bc7_encoder: None,
            mip_build_limits: TextureMipBuildLimits::default(),
        }
    }

    pub fn with_settings(mut self, settings: TextureImportSettings) -> Self {
        self.default_settings = settings;
        self
    }

    /// 原Legacy及显式配方的冷解码/工作链容量；零额度拒绝，不提高decoder原上限。
    pub fn with_mip_build_limits(mut self, limits: TextureMipBuildLimits) -> Self {
        self.mip_build_limits = limits;
        self
    }

    /// 仅冷 Cook 注入实际编码器；默认运行时无需任何原生库。
    pub fn with_bc7_encoder(mut self, encoder: Arc<dyn Bc7Encoder>) -> Self {
        self.bc7_encoder = Some(encoder);
        self
    }
}
impl Default for TextureImporter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "texture_importer/bc7_tests.rs"]
mod bc7_tests;
#[cfg(test)]
#[path = "texture_importer/tests.rs"]
mod tests;
