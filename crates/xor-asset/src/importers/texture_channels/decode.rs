//! 有界格式与尺寸准入；颜色不降精度，作者选定的 16bit 线性 alpha 严格归一。
use super::*;
pub(super) struct Description {
    pub size: [u32; 2],
    pub native: u64,
    pub has_alpha: bool,
}
fn reader(
    bytes: &[u8],
    limits: TextureChannelLimits,
) -> XorResult<image::ImageReader<Cursor<&[u8]>>> {
    let format = image::guess_format(bytes).map_err(error)?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return Err(error("首版通道来源只接受 PNG/JPEG"));
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    let mut native = image::Limits::no_limits();
    native.max_image_width = Some(limits.max_dimension);
    native.max_image_height = Some(limits.max_dimension);
    native.max_alloc = Some(limits.max_decoded_bytes.min(limits.max_working_bytes));
    reader.limits(native);
    Ok(reader)
}
pub(super) fn describe(
    bytes: &[u8],
    limits: TextureChannelLimits,
    allow_linear_16: bool,
) -> XorResult<Description> {
    let decoder = reader(bytes, limits)?.into_decoder().map_err(error)?;
    let color = decoder.color_type();
    let eight = matches!(
        color,
        image::ColorType::L8
            | image::ColorType::La8
            | image::ColorType::Rgb8
            | image::ColorType::Rgba8
    );
    let sixteen = matches!(
        color,
        image::ColorType::L16
            | image::ColorType::La16
            | image::ColorType::Rgb16
            | image::ColorType::Rgba16
    );
    if !(eight || allow_linear_16 && sixteen) {
        return Err(error("颜色不能隐式降为 8bit，alpha 仅接受整数 8/16bit"));
    }
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width.max(height) > limits.max_dimension {
        return Err(error("通道尺寸为零或超过额度"));
    }
    Ok(Description {
        size: [width, height],
        native: decoder.total_bytes(),
        has_alpha: matches!(
            color,
            image::ColorType::La8
                | image::ColorType::Rgba8
                | image::ColorType::La16
                | image::ColorType::Rgba16
        ),
    })
}

/// 只提取作者所选通道；灰度 RGB 共用亮度，没有 alpha 时不能选择 Alpha。
pub(super) fn mask(
    bytes: &[u8],
    limits: TextureChannelLimits,
    channel: TextureSourceChannel,
) -> XorResult<Vec<u8>> {
    let decoder = reader(bytes, limits)?.into_decoder().map_err(error)?;
    let image = image::DynamicImage::from_decoder(decoder).map_err(error)?;
    let channels = image.color().channel_count() as usize;
    let index = match channel {
        TextureSourceChannel::Alpha if channels == 2 || channels == 4 => channels - 1,
        TextureSourceChannel::Alpha => return Err(error("来源没有作者 alpha")),
        _ if channels <= 2 => 0,
        TextureSourceChannel::Red => 0,
        TextureSourceChannel::Green => 1,
        TextureSourceChannel::Blue => 2,
    };
    use image::DynamicImage::*;
    Ok(match image {
        ImageLuma8(v) => select8(v.into_raw(), channels, index),
        ImageLumaA8(v) => select8(v.into_raw(), channels, index),
        ImageRgb8(v) => select8(v.into_raw(), channels, index),
        ImageRgba8(v) => select8(v.into_raw(), channels, index),
        ImageLuma16(v) => select16(v.into_raw(), channels, index),
        ImageLumaA16(v) => select16(v.into_raw(), channels, index),
        ImageRgb16(v) => select16(v.into_raw(), channels, index),
        ImageRgba16(v) => select16(v.into_raw(), channels, index),
        _ => return Err(error("alpha 不接受 HDR 浮点通道")),
    })
}
fn select8(samples: Vec<u8>, channels: usize, index: usize) -> Vec<u8> {
    samples.chunks_exact(channels).map(|v| v[index]).collect()
}
fn select16(samples: Vec<u16>, channels: usize, index: usize) -> Vec<u8> {
    // 整数线性归一并四舍五入；绝不对 opacity 使用颜色 gamma 转换。
    samples
        .chunks_exact(channels)
        .map(|v| ((u32::from(v[index]) * 255 + 32767) / 65535) as u8)
        .collect()
}
pub(super) fn rgba(bytes: &[u8], limits: TextureChannelLimits) -> XorResult<Vec<u8>> {
    let decoder = reader(bytes, limits)?.into_decoder().map_err(error)?;
    Ok(image::DynamicImage::from_decoder(decoder)
        .map_err(error)?
        .into_rgba8()
        .into_raw())
}
