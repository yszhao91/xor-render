//! 冷wire合同；原HDR输入、独立字段位模式与exact额度，不证明GPU卷积质量。
mod fidelity;
mod rejection;

use super::*;
fn source() -> super::super::EnvironmentPayload {
    let mut bytes = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\nEXPOSURE=1.2500\nEXPOSURE=2e0\nPRIMARIES=0.6400001 0.33 0.30 0.60 0.15 0.06 0.3127 0.3290\n\n-Y 1 +X 2\n".to_vec();
    bytes.extend_from_slice(&[128, 64, 32, 130, 16, 32, 64, 128]);
    super::super::decode::from_bytes(&bytes, &Default::default(), &Default::default()).unwrap()
}
fn resign(bytes: &mut [u8]) {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(DIGEST_DOMAIN);
    hash.update(&bytes[..40]);
    hash.update(&bytes[72..]);
    bytes[40..72].copy_from_slice(&hash.finalize());
}
