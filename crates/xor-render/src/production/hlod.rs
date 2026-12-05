//! 作者静态代理模式；旧默认继续使用精确原件，不承诺分区流送或自动生成。
mod diagnostics;
mod hash;
pub use diagnostics::HlodFrameDiagnostics;
mod proof_tree;
mod source_proof;
#[cfg(feature = "wgpu-backend")]
pub(crate) use proof_tree::HlodProofDelta;
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) use proof_tree::HlodProofTree;
#[cfg(feature = "wgpu-backend")]
pub(crate) use source_proof::directory_digest;
#[cfg(any(feature = "wgpu-backend", test))]
pub(crate) use source_proof::{cached_object_digest, HlodAssetDigests};
pub use source_proof::{capture_hlod_source_proof, verify_hlod_source_proofs};
#[cfg(test)]
mod tests;

/// 显式选择跨对象层次代理；所有几何/材质仍由原资产账本保持驻留。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HlodMode {
    #[default]
    Disabled,
    AuthoredStatic,
}
