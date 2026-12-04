//! 正规HDR/受限头/元数据和CPU准入合同；不以CPU载荷证明GPU IBL完成。
use super::*;
mod admission;
mod decoding;
mod malformed;
mod probe;
const HDR: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/environment/radiance-values.hdr"
));
fn bytes(header: &str, width: u32, height: u32, pixel: [u8; 4]) -> Vec<u8> {
    let mut result =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n{header}\n-Y {height} +X {width}\n")
            .into_bytes();
    result.extend(pixel.repeat((width * height) as usize));
    result
}
fn decode(bytes: &[u8]) -> Result<EnvironmentPayload, EnvironmentImportError> {
    super::decode::from_bytes(
        bytes,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    )
}
