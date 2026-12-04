//! 空间 BVH 的持久拓扑、有限簇 refit 与同 encoder GPU 上传。
pub(super) mod coarse;
mod compute;
pub(super) mod maintenance;
mod rebuild;
mod refit;
mod refit_lookup;
mod spatial;
#[cfg(test)]
mod tests;
mod topology;
mod types;
mod upload;

pub(in crate::canvas_wgpu) use coarse::SpatialFramePlan;
pub(super) use compute::HierarchyCompute;
pub(in crate::canvas_wgpu) use maintenance::SpatialMaintenancePlan;
pub(in crate::canvas_wgpu::scene) use rebuild::AdmittedSpatialRebuildPlan as SpatialRebuildPlan;
pub(in crate::canvas_wgpu::scene) use refit::SpatialRefit;
pub(in crate::canvas_wgpu::scene) use types::{HierarchyState, SpatialTree};
use types::{LEAF_ITEMS, ROOT_LEAVES, SpatialNode};
