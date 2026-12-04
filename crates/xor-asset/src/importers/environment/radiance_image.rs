//! 任意二维RGBE共享核；不改变原Environment的全景语义或公开载荷边界。
use super::{
    codec, decode, header, EnvironmentImportContext, EnvironmentImportError as Error,
    EnvironmentMetadata,
};
use std::io::Cursor;

/// 共用解码核的有限二维图像结果；全景资格由原Environment入口单独验证。
type DecodedImage = (u32, u32, Vec<[f32; 4]>, EnvironmentMetadata);

pub(in crate::importers) fn decode_image(
    encoded: &[u8],
    context: EnvironmentImportContext,
) -> Result<DecodedImage, Error> {
    context.admit_header(encoded.len() as u64)?;
    let actual = header::read_image(&mut Cursor::new(encoded), &context)?;
    let pixels = u64::from(actual.width)
        .checked_mul(u64::from(actual.height))
        .and_then(|n| n.checked_mul(48))
        .ok_or(Error::CapacityOverflow)?;
    let peak = pixels
        .checked_add(encoded.len() as u64)
        .and_then(|n| n.checked_add(context.header_allowance_bytes().ok()?))
        .and_then(|n| n.checked_add(context.retained_source_bytes))
        .ok_or(Error::CapacityOverflow)?;
    super::context::check("二维HDR联合导入CPU峰值", peak, context.max_cpu_peak_bytes)?;
    let rgba = decode::decode_pixels(encoded, &actual)?;
    super::validation::samples(&rgba)?;
    Ok((actual.width, actual.height, rgba, actual.metadata))
}
pub(in crate::importers) fn encode_metadata(value: &EnvironmentMetadata) -> Result<Vec<u8>, Error> {
    codec::encode_hdr_metadata(value)
}
pub(in crate::importers) fn decode_metadata(bytes: &[u8]) -> Result<EnvironmentMetadata, Error> {
    codec::decode_hdr_metadata(bytes)
}
