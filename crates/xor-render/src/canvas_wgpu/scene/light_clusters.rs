//! 逐视图局部灯候选位图：Compute 按灯体覆盖写入，Fragment 按源顺序消费。
//!
//! 可选XY位集与全局Z位集交集，不依赖深度预通道；不是联合三维稀疏簇。
//! 灯球/锥的最终距离和角度判断由共享表面 Shader 完成，策略收益以实测为准。
mod compute;
mod depth;
#[cfg(test)]
mod depth_gpu_edges;
#[cfg(test)]
mod depth_gpu_support;
#[cfg(test)]
mod depth_gpu_tests;
#[cfg(test)]
mod depth_tests;
pub(super) mod directory;
#[cfg(test)]
mod gpu_tests;
mod params;
mod plan;
#[cfg(test)]
mod tests;
mod view;

pub(super) use compute::LightClusters;
pub(super) use depth::DepthParams;
pub(super) use directory::{DirectoryLayout, DirectoryProgram, DirectoryResources, DirectoryStage};
pub(super) use params::ValidatedClusterParams;
pub(super) use plan::{ClusterError, ClusterPlan, MAX_TILE_ATOMIC_WRITES, PARAM_BYTES, supported};
pub(super) use view::ClusterView;
