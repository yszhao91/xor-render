//! 环境资源纯计划、实际计算生成与按编码器持有的逻辑容量合同。
//! 固定算法：XOR_CUBE_HDR16F_ADAPTIVE_AREA16_CROSSFACE4_SOURCE32_LAMBERT6144_GGX256_DFG512_V2。
mod allocation;
mod bank;
mod binding;
mod binding_cache;
pub(super) mod budget;
mod cache;
mod capabilities;
mod collect;
mod commit;
mod dispatch;
mod encoding;
mod hdr_commit;
mod layout;
mod lifetime;
mod parameters;
mod pipeline;
mod plan;
mod planned_graph;
mod planning;
mod probes;
mod recipe_bindings;
mod recipes;
mod scratch;
mod sheen;
mod sky_binding;
mod state;
mod stats;
mod streaming;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod tickets;
mod types;

pub(in crate::canvas_wgpu) use binding::{
    EnvironmentBindingSnapshot, EnvironmentBufferBinding, EnvironmentTextureBinding,
};
pub(in crate::canvas_wgpu) use capabilities::{EnvironmentCapabilities, EnvironmentPipelineFlavor};
pub(in crate::canvas_wgpu) use encoding::EnvironmentCookExecution;
pub(in crate::canvas_wgpu) use plan::{
    EnvironmentFramePlan, EnvironmentPlanInputs, EnvironmentPlanningBase,
};
pub(in crate::canvas_wgpu) use planned_graph::EnvironmentPlannedGraph;
pub(in crate::canvas_wgpu::scene) use sheen::demand as sheen_demand;
pub(in crate::canvas_wgpu) use sheen::{
    PreparedSheenPrograms, SceneSheenPlan, SheenEnvironmentBindingSnapshot,
};
#[cfg(test)]
pub(in crate::canvas_wgpu) use sheen::{SheenCookExecution, SheenEnvironmentPlan};
pub(in crate::canvas_wgpu) use sky_binding::EnvironmentSkyBindingSnapshot;
pub(in crate::canvas_wgpu) use state::EnvironmentState;
#[cfg(test)]
pub(in crate::canvas_wgpu) use test_support::EnvironmentTestOutputs;

#[cfg(test)]
pub(in crate::canvas_wgpu) use binding_cache::observation::CookBindingSnapshot;

#[cfg(test)]
mod dfg_sentinel;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use dfg_sentinel::DfgSubmissionSentinel;

pub(in crate::canvas_wgpu::scene) use probes::binding::ReflectionProbeBindingSnapshot;
pub(in crate::canvas_wgpu) use probes::{EnvironmentProbePlan, SceneProbeInputs};

pub(in crate::canvas_wgpu) use pipeline::CookPipelines;
pub(in crate::canvas_wgpu) use probes::programs::PreparedProbeCookPrograms;

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use probes::ProbeRow;
