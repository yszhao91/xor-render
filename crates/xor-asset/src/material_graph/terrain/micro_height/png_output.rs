//! 有界编码器输出，超过预付额度时错误返回而不是无上界Vec增长。
use crate::bounded_output::BoundedOutput;
use image::{ImageEncoder, RgbaImage};
use xor_base::{XorError, XorResult};

pub(super) fn encode(image: RgbaImage, limit: u64) -> XorResult<Vec<u8>> {
    let limit = usize::try_from(limit).map_err(|_| XorError::message("PNG额度超出平台usize"))?;
    let mut output = BoundedOutput::new(limit as u64);
    image::codecs::png::PngEncoder::new(&mut output)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| XorError::message(format!("地表PNG编码失败：{e}")))?;
    // PNG Writer Drop 补 IEND 的错误不会传给 ImageEncoder，必须检查原 writer。
    output
        .into_bytes()
        .map_err(|e| XorError::message(format!("地表PNG编码失败：{e}")))
}
