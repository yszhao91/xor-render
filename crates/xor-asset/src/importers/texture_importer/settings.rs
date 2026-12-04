//! 新配方严格解析；Legacy保留既有字段解析结果，不改历史字节。
use super::*;
use xor_base::XorError;
impl TextureImporter {
    pub(super) fn get_settings(
        &self,
        options: &ImportOptions,
        use_default_recipe: bool,
    ) -> XorResult<TextureImportSettings> {
        let mut settings = self.default_settings.clone();
        settings.mip_recipe = match options.metadata.get("mip_recipe") {
            Some(value) => TextureMipRecipe::from_metadata(Some(value))?,
            None if use_default_recipe => settings.mip_recipe,
            None => TextureMipRecipe::LegacyBytes,
        };
        settings.normal_statistics = match options.metadata.get("normal_statistics") {
            Some(value) => TextureNormalStatistics::from_metadata(Some(value))?,
            None if use_default_recipe => settings.normal_statistics,
            None => TextureNormalStatistics::Disabled,
        };
        let strict = settings.mip_recipe != TextureMipRecipe::LegacyBytes;
        if strict
            && options.metadata.keys().any(|key| {
                !matches!(
                    key.as_str(),
                    "format"
                        | "generate_mipmaps"
                        | "srgb"
                        | "max_size"
                        | "mip_recipe"
                        | "normal_statistics"
                )
            })
        {
            return Err(XorError::message("显式纹理 mip 配方包含未知导入字段"));
        }
        if let Some(format) = options.metadata.get("format") {
            settings.format = match format.as_str() {
                "rgba8" => TextureFormat::Rgba8,
                "rgb8" => TextureFormat::Rgb8,
                "rgba16" => TextureFormat::Rgba16,
                "rgba32f" => TextureFormat::Rgba32F,
                "bc1" => TextureFormat::Bc1,
                "bc3" => TextureFormat::Bc3,
                "bc7" => TextureFormat::Bc7,
                _ if strict => return Err(XorError::message("显式纹理 mip 格式无效")),
                _ => settings.format,
            };
        }
        read_bool(
            options,
            "generate_mipmaps",
            &mut settings.generate_mipmaps,
            strict,
        )?;
        read_bool(options, "srgb", &mut settings.srgb, strict)?;
        if let Some(value) = options.metadata.get("max_size") {
            match value.parse() {
                Ok(size) => settings.max_size = size,
                Err(_) if strict => return Err(XorError::message("max_size必须是u32")),
                Err(_) => {}
            }
        }
        if let Some(quality) = options.compression_quality {
            settings.compression_quality = quality;
        }
        if strict
            && (settings.compression_quality > 100
                || !matches!(settings.format, TextureFormat::Rgba8 | TextureFormat::Bc7))
        {
            return Err(XorError::message("显式mip配方质量或生产格式无效"));
        }
        settings.mip_recipe.validate_srgb(settings.srgb)?;
        settings
            .normal_statistics
            .validate_recipe(settings.mip_recipe, settings.srgb)?;
        Ok(settings)
    }
}
fn read_bool(options: &ImportOptions, key: &str, target: &mut bool, strict: bool) -> XorResult<()> {
    if let Some(value) = options.metadata.get(key) {
        if strict && value != "true" && value != "false" {
            return Err(XorError::message(format!("{key}必须为true或false")));
        }
        *target = value == "true";
    }
    Ok(())
}
