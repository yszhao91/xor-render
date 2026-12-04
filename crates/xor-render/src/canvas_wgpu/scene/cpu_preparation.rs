//! 原SceneMesh的单候选CPU准备；不拥有线程池、世界或第二资产银行。
mod budget;
mod cancel;
mod capacity;
mod metadata;
mod profile;
pub(in crate::canvas_wgpu) mod publication;
mod sources;
#[cfg(test)]
mod tests;
mod worker;
pub(in crate::canvas_wgpu::scene) use budget::mesh_bytes as mesh_capacity_bytes;
pub(in crate::canvas_wgpu::scene) use cancel::checkpoint;
pub use metadata::SceneCpuMetadataLease;
pub use profile::SceneCpuProfile;
pub(in crate::canvas_wgpu) use publication::SceneCpuState;
pub use worker::PreparedSceneCpu;
