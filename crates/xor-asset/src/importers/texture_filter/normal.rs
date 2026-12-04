//! 全部已处理作者法线为+Y；确定退化方向避免NaN和平台随意回退。
use xor_base::{XorError, XorResult};
pub(in crate::importers) fn decode(bytes: [u8; 4]) -> XorResult<[f64; 4]> {
    normalize([
        f64::from(bytes[0]) / 255.0 * 2.0 - 1.0,
        f64::from(bytes[1]) / 255.0 * 2.0 - 1.0,
        f64::from(bytes[2]) / 255.0 * 2.0 - 1.0,
        f64::from(bytes[3]) / 255.0,
    ])
}
pub(super) fn normalize(mut pixel: [f64; 4]) -> XorResult<[f64; 4]> {
    if pixel.iter().any(|n| !n.is_finite()) {
        return Err(XorError::message("法线 mip 中间方向非有限"));
    }
    let squared = pixel[0] * pixel[0] + pixel[1] * pixel[1] + pixel[2] * pixel[2];
    if squared <= 1e-24 {
        pixel[..3].copy_from_slice(&[0.0, 0.0, 1.0]);
    } else {
        let length = squared.sqrt();
        for channel in &mut pixel[..3] {
            *channel /= length;
        }
    }
    Ok(pixel)
}
pub(super) fn encode(pixel: [f64; 4]) -> [u8; 4] {
    [
        super::color::linear_byte(pixel[0] * 0.5 + 0.5),
        super::color::linear_byte(pixel[1] * 0.5 + 0.5),
        super::color::linear_byte(pixel[2] * 0.5 + 0.5),
        super::color::linear_byte(pixel[3]),
    ]
}
