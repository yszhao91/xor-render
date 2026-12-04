//! 原源法线矩的冷构建；独立统计不从已归一化作者mip恢复。
mod build;
mod codec;
mod digest;
mod half;
mod standalone;
#[cfg(test)]
mod tests;
mod types;
mod validation;
pub(in crate::importers) use build::build;
pub(in crate::importers) use codec::{read, write_into, BorrowedChain};
pub(in crate::importers) use standalone::check_decode_peak;
pub use types::{
    NormalMomentChain, NormalMomentFlags, NormalMomentMip, NormalMomentProvenance,
    TextureNormalStatistics,
};
/// [-1,1]范围binary16最近偶数量化的逐分量绝对误差上限。
pub const NORMAL_MOMENT_HALF_ERROR: f64 = 1.0 / 4096.0;
/// Qzz两项重建与m外积误差的矩阵无穷范数界，不表示原矩精确PSD。
pub const NORMAL_MOMENT_PSD_ERROR: f64 =
    10.0 * NORMAL_MOMENT_HALF_ERROR + 3.0 * NORMAL_MOMENT_HALF_ERROR * NORMAL_MOMENT_HALF_ERROR;
