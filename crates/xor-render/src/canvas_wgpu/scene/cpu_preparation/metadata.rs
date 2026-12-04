//! 成功来源metadata只借原SceneCPU字节账本；不拥有GPU句柄、另一额度或资源银行。
use super::{budget, SceneCpuProfile};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceLease},
    CanvasRenderError,
};

/// 有意义的opaque持票：不公开通用ledger/分配id，Clone只共持一次原租约。
/// 宿主按metadata struct/Arc与实际out-of-line容量一次计费，不重复已收费payload/IR。
#[derive(Clone, Debug)]
pub struct SceneCpuMetadataLease {
    lease: ResourceLease,
}
impl SceneCpuMetadataLease {
    /// 已收费逻辑字节，不代表allocator/RSS或驱动显存。最后共享持票者释放后退款。
    pub fn bytes(&self) -> u64 {
        self.lease.bytes()
    }
}
impl SceneCpuProfile {
    /// 仅有真实profile才能借其原geometry CPU quota；旧成功来源与新候选并存合计。
    /// CPU-only宿主没有profile时必须保留未计设备预算的事实，不能另建假profile/ledger。
    pub fn retain_source_metadata(
        &self,
        bytes: u64,
    ) -> Result<SceneCpuMetadataLease, CanvasRenderError> {
        retain(&self.owner.budget, bytes)
    }
}
fn retain(
    account: &ResourceBudget,
    bytes: u64,
) -> Result<SceneCpuMetadataLease, CanvasRenderError> {
    let mut reserved = account.reserve(bytes).map_err(budget::error)?;
    Ok(SceneCpuMetadataLease {
        lease: reserved.lease(bytes).map_err(budget::error)?,
    })
}
#[cfg(test)]
mod tests;
