//! producer源集合按职责仅轻装配。
use sha2::Sha256;
mod chunk0;
mod chunk1;
mod chunk2;
mod chunk3;
mod chunk4;
pub(super) fn feed(h: &mut Sha256) {
    chunk0::feed(h);
    chunk1::feed(h);
    chunk2::feed(h);
    chunk3::feed(h);
    chunk4::feed(h);
}
