//! 仅测试：冻结R19参考/消融和阶段观测，不向生产加入时钟或旧扫描路径。
use super::{quantization, EnvironmentAssetError, EnvironmentQuantization};
use std::sync::Arc;
mod reference;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(super) enum CpuPreparationVariant {
    Reference,
    TrustedScalar,
    TrustedBulk,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub(super) struct CpuPreparationTimings {
    pub validation_cpu_us: f64,
    pub hash_cpu_us: f64,
    /// 包含旧/新pack本体及输出Vec→Arc发布，不单独冒称SIMD执行耗时。
    pub pack_cpu_us: f64,
    /// 完整key/预算/hash/pack/metadata/资产装配；段间clock及胶水也在此范围。
    pub total_cpu_us: f64,
}

pub(super) fn pack_for_test(
    rgba: &[[f32; 4]],
    variant: CpuPreparationVariant,
) -> Result<(Arc<[u8]>, EnvironmentQuantization), EnvironmentAssetError> {
    match variant {
        CpuPreparationVariant::Reference | CpuPreparationVariant::TrustedScalar => {
            reference::pack(rgba)
        }
        CpuPreparationVariant::TrustedBulk => quantization::pack(rgba),
    }
}
