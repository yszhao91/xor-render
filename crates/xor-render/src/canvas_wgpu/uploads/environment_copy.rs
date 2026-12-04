//! 环境 Copy 的完成事实与来源额度；不反向依赖场景状态。
mod encoding;
mod receipt;
mod rows;
mod snapshot;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu) use receipt::{CopyDomain, CopyFragmentReceipt, ReplayableCopyReceipt};
pub(in crate::canvas_wgpu) use rows::EnvironmentSourceRows;
pub(in crate::canvas_wgpu) use snapshot::EnvironmentReplaySnapshot;
pub(in crate::canvas_wgpu) const ENVIRONMENT_SOURCE_COPY_BUDGET: u64 = 8 * 1024 * 1024;
