//! 同一次规范化结果用于执行/receipt/store，冷重载不依赖隐式typed设置。
use super::*;
use std::borrow::Cow;
impl TextureImporter {
    pub(super) fn normalize_texture_options<'a>(
        &self,
        options: &'a ImportOptions,
    ) -> XorResult<Cow<'a, ImportOptions>> {
        let settings = self.get_settings(options, true)?;
        let legacy = settings.mip_recipe == TextureMipRecipe::LegacyBytes;
        if legacy
            && !options.metadata.contains_key("mip_recipe")
            && !options.metadata.contains_key("normal_statistics")
        {
            return Ok(Cow::Borrowed(options));
        }
        let mut normalized = options.clone();
        if let Some(value) = settings.normal_statistics.metadata_value() {
            normalized
                .metadata
                .insert("normal_statistics".into(), value.into());
        } else if self.default_settings.normal_statistics != TextureNormalStatistics::Disabled {
            // 非默认factory必须保留显式关闭；移键会在重复规范化时再次启用统计。
            normalized
                .metadata
                .insert("normal_statistics".into(), "disabled".into());
        } else {
            normalized.metadata.remove("normal_statistics");
        }
        // 非Legacy factory的显式legacy是最窄例外：保留override及实际四设置。
        // 不能移键后在下一次规范化又恢复factory的非Legacy默认值。
        let retain_legacy =
            legacy && self.default_settings.mip_recipe != TextureMipRecipe::LegacyBytes;
        if legacy && !retain_legacy {
            normalized.metadata.remove("mip_recipe");
        } else {
            normalized.metadata.insert(
                "mip_recipe".into(),
                settings
                    .mip_recipe
                    .metadata_value()
                    .unwrap_or_else(|| "legacy".into()),
            );
            normalized
                .metadata
                .insert("format".into(), format_name(settings.format).into());
            normalized.metadata.insert(
                "generate_mipmaps".into(),
                settings.generate_mipmaps.to_string(),
            );
            normalized
                .metadata
                .insert("srgb".into(), settings.srgb.to_string());
            normalized
                .metadata
                .insert("max_size".into(), settings.max_size.to_string());
        }
        // compression_quality保留原None/Some；默认80继续由既有合同解析。
        if normalized == *options {
            Ok(Cow::Borrowed(options))
        } else {
            Ok(Cow::Owned(normalized))
        }
    }
}
fn format_name(format: TextureFormat) -> &'static str {
    match format {
        TextureFormat::Rgba8 => "rgba8",
        TextureFormat::Rgb8 => "rgb8",
        TextureFormat::Rgba16 => "rgba16",
        TextureFormat::Rgba32F => "rgba32f",
        TextureFormat::Bc1 => "bc1",
        TextureFormat::Bc3 => "bc3",
        TextureFormat::Bc7 => "bc7",
    }
}
