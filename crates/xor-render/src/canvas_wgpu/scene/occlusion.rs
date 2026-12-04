//! E41 M1当前帧真实深度/HZB producer；这里没有遮挡查询或可见性拒绝入口。
mod budget_diagnostics;
mod capabilities;
mod catalog;
mod catalog_gpu;
mod encoding;
mod error;
mod graph;
mod input_validation;
mod layout;
mod pipeline;
mod planning;
mod recipes;
mod resources;
mod shader_source;
mod snapshot;
mod state;
pub(in crate::canvas_wgpu::scene) use snapshot::HzbSnapshot;
#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(super) use test_support::OcclusionTestView;
#[cfg(test)]
mod tests;

pub(super) use capabilities::OcclusionCapabilities;
pub(super) use encoding::{PyramidTimestamps, SeedInputBuffers};
pub(super) use error::OcclusionProducerError;
pub(super) use pipeline::{OcclusionProgramStage, ScenePipelineInputs};
pub(super) use planning::{OcclusionFramePlan, OcclusionPlanInputs, SeedInputCapacities};
pub(super) use state::{OcclusionProducer, OcclusionProducerStats, OcclusionViewDesc};

const MAX_SEED_INSTANCES: usize = 4096;
const MAX_SEED_BINS: usize = 64;
const MAX_INDICES_PER_INSTANCE: u32 = 96;
const MAX_SEED_INDICES: u64 = 262_144;
const MAX_MIP_RECIPES: usize = 4096;
