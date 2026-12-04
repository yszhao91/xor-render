//! 原纹理缓存内的真实配对owner；没有独立账本或另一个资产权威。
mod binding;
mod commit;
mod owner;
mod plan;
pub(super) use owner::{MomentCache, MomentPair, MomentRevision, MomentTexture};
pub(super) use plan::MomentPlan;
pub(super) use plan::validation::{gpu_flags, validate_sources};
#[cfg(test)]
mod footprint_tests;
#[cfg(test)]
mod test_source;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use test_source::assets as normal_moment_test_assets;
