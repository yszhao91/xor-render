//! XORMDL20-v2/v3/v4/v5/v6/v7/v8：小metadata与无padding的typed二进制bank；旧JSON必须重新Cook。
use super::*;
use sha2::{Digest, Sha256};
mod decode;
mod encode;
mod image_banks;
mod preflight;
mod read_plan;
pub use read_plan::validate_encoded_model_payload;
mod banks;
mod morph;
mod schema;
mod skin;
mod validation;
pub use decode::decode_model_payload;
pub use encode::encode_model_payload;
pub(super) use validation::{texture_bytes, validate};
const MAGIC: &[u8; 8] = b"XORMDL20";
const HEADER: usize = 58;
fn fail(message: &str) -> XorError {
    XorError::message(format!("模型载荷: {message}"))
}
fn checked_add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(source::budget_error)
}
fn bytes_slice(data: &[u8], span: schema::Span) -> XorResult<&[u8]> {
    let end = checked_add(span.offset, span.bytes)?;
    let start = usize::try_from(span.offset).map_err(source::io_error)?;
    let end = usize::try_from(end).map_err(source::io_error)?;
    data.get(start..end).ok_or_else(|| fail("bank范围越界"))
}
