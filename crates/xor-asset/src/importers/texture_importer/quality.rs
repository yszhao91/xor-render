//! 新配方先由实际decoder尺寸/输出容量准入，再创建RGBA及浮点工作链。
use super::super::texture_filter::{build, FilterPlan};
use super::*;
use image::ImageDecoder;
use xor_base::XorError;
impl TextureImporter {
    pub(super) fn load_quality_payload(
        &self,
        path: &Path,
        settings: &TextureImportSettings,
    ) -> XorResult<TexturePayload> {
        super::images::reject_environment(path)?;
        let mut reader = image::ImageReader::open(path)
            .map_err(image_error)?
            .with_guessed_format()
            .map_err(image_error)?;
        if matches!(
            reader.format(),
            Some(image::ImageFormat::Hdr | image::ImageFormat::OpenExr)
        ) {
            return Err(XorError::message(
                "HDR请使用EnvironmentImporter；普通材质mip不能截成RGBA8",
            ));
        }
        // 外部non_exhaustive类型不能用struct literal；马上设置实际max_alloc。
        let mut limits = image::Limits::no_limits();
        limits.max_alloc = Some(self.mip_build_limits.max_decoded_bytes);
        reader.limits(limits);
        let decoder = reader.into_decoder().map_err(image_error)?;
        let (width, height) = decoder.dimensions();
        let rgba = u64::from(width)
            .checked_mul(height.into())
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| XorError::message("RGBA解码容量溢出"))?;
        let native = decoder.total_bytes();
        let decoded = if decoder.color_type() == image::ColorType::Rgba8 {
            native
        } else {
            native
                .checked_add(rgba)
                .ok_or_else(|| XorError::message("RGBA转换全活容量溢出"))?
        };
        let plan = FilterPlan::new([width, height], decoded, settings, self.mip_build_limits)?;
        let image = image::DynamicImage::from_decoder(decoder)
            .map_err(image_error)?
            .into_rgba8();
        if image.dimensions() != (width, height) {
            return Err(XorError::message("实际解码尺寸与准入计划不符"));
        }
        build(image.into_raw(), plan, settings)
    }
}
fn image_error(error: impl std::fmt::Display) -> XorError {
    XorError::message(format!("显式mip图片解码失败: {error}"))
}
