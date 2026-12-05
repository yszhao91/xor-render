//! BC7 派生载荷的单权威数据、摘要与编码抽象；运行时不链接原生编码器。
mod digest;
mod types;
mod validation;

pub use digest::{author_digest, encoded_payload_digest, encoded_payload_digest_from_mips};
pub use types::{Bc7Encoder, Bc7Mip, CookedBc7Chain};
pub(crate) use validation::{byte_len, check_chain, MAX_BYTES};

#[cfg(test)]
mod tests;
