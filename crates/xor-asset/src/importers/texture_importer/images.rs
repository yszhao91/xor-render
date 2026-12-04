//! 原作者解码前复用整链预算；RGBA转换、Legacy尺寸设置与mip字节算法保持。
use super::*;
use image::{GenericImageView, ImageDecoder};
use xor_base::XorError;
impl TextureImporter {
    pub(super) fn load_image(
        &self,
        path: &Path,
        settings: &TextureImportSettings,
    ) -> XorResult<(Vec<u8>, u32, u32)> {
        reject_environment(path)?;
        // 延续原image::open按后缀选decoder；不增加第二Parser或嗅探兼容分支。
        let file = std::fs::File::open(path).map_err(decode_error)?;
        let source_bytes = file.metadata().map_err(decode_error)?.len();
        let mut source = super::source_reader::SourceReader::new(
            file,
            source_bytes,
            self.mip_build_limits.max_working_bytes,
        )
        .map_err(decode_error)?;
        let mut reader = image::ImageReader::new(std::io::BufReader::new(&mut source));
        if let Ok(format) = image::ImageFormat::from_path(path) {
            reader.set_format(format);
        }
        let mut decoder_limits = image::Limits::default();
        decoder_limits.max_alloc = Some(
            decoder_limits
                .max_alloc
                .unwrap_or(u64::MAX)
                .min(self.mip_build_limits.max_decoded_bytes)
                .min(self.mip_build_limits.max_working_bytes),
        );
        reader.limits(decoder_limits.clone());
        let mut decoder = reader.into_decoder().map_err(decode_error)?;
        let (width, height) = decoder.dimensions();
        let native = decoder.total_bytes();
        // Legacy仍to_rgba8复制原图，native与RGBA必须同时计费。复用原成本核，
        // 连首导/直接预览也先收费；max_size是后续缩小，不能绕过原源解码预算。
        super::roles::plan::joint(
            [width, height],
            native,
            false,
            super::roles::plan::CompressedSource::ThroughBuild(source_bytes),
            std::slice::from_ref(settings),
            0,
            self.mip_build_limits,
        )?;
        // 与image0.25.5原ImageReader::decode相同：输出native占用先从decoder额度扣除。
        decoder_limits.reserve(native).map_err(decode_error)?;
        decoder.set_limits(decoder_limits).map_err(decode_error)?;
        let image = image::DynamicImage::from_decoder(decoder).map_err(decode_error)?;
        source.finish().map_err(decode_error)?;
        if image.dimensions() != (width, height) {
            return Err(XorError::message("Legacy实际解码尺寸与预算计划不同"));
        }
        Ok((image.to_rgba8().into_raw(), width, height))
    }

    pub(super) fn resize_if_needed(
        &self,
        data: Vec<u8>,
        width: u32,
        height: u32,
        max_size: u32,
    ) -> (Vec<u8>, u32, u32) {
        if max_size == 0 || (width <= max_size && height <= max_size) {
            return (data, width, height);
        }
        let scale = max_size as f32 / width.max(height) as f32;
        let new_width = ((width as f32 * scale) as u32).max(1);
        let new_height = ((height as f32 * scale) as u32).max(1);
        let image =
            image::RgbaImage::from_raw(width, height, data).expect("已解码 RGBA8 尺寸必须有效");
        let resized = image::imageops::resize(
            &image,
            new_width,
            new_height,
            image::imageops::FilterType::Lanczos3,
        );
        (resized.into_raw(), new_width, new_height)
    }

    pub(super) fn generate_mipmaps(&self, data: &[u8], width: u32, height: u32) -> Vec<Vec<u8>> {
        let mut mipmaps = vec![data.to_vec()];
        let mut current_width = width;
        let mut current_height = height;
        while current_width > 1 || current_height > 1 {
            let next_width = (current_width / 2).max(1);
            let next_height = (current_height / 2).max(1);
            let image = image::RgbaImage::from_raw(
                current_width,
                current_height,
                mipmaps.last().cloned().expect("base mip exists"),
            )
            .expect("mip RGBA8 尺寸必须有效");
            mipmaps.push(
                image::imageops::resize(
                    &image,
                    next_width,
                    next_height,
                    image::imageops::FilterType::Lanczos3,
                )
                .into_raw(),
            );
            current_width = next_width;
            current_height = next_height;
        }
        mipmaps
    }
}

pub(super) fn reject_environment(path: &Path) -> XorResult<()> {
    // HDR照明必须保留线性浮点；EXR尚未支持，不能自动截成RGBA8。
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("hdr") || extension.eq_ignore_ascii_case("exr")
        })
    {
        return Err(XorError::message(
            "HDR请使用EnvironmentImporter；EXR照明环境尚未支持",
        ));
    }
    Ok(())
}

fn decode_error(error: impl std::fmt::Display) -> XorError {
    XorError::message(format!("Legacy图片解码失败：{error}"))
}
