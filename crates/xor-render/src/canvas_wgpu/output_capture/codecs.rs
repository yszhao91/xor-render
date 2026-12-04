//! 只编码已读回的原字节；固定无损格式采用有界逐行writer，无第二HDR资产codec。
mod exr;
mod png;
#[cfg(test)]
pub(super) mod tests;
pub(super) use exr::write_exr;
pub(super) use png::write_png;
