//! 指定HDR局部探针与global共用原环境预算、Cook程序及DFG，最多两active/一candidate。
mod admission;
pub(super) mod binding;
mod commit;
mod diagnostics;
mod encoding;
mod finish;
mod geometry;
mod graph;
mod graph_owners;
mod graph_resources;
mod packet;
mod parameters;
mod plan;
mod planning;
pub(super) mod programs;
mod scene_plan;
mod selection;
mod state;

pub(in crate::canvas_wgpu) use parameters::ProbeParameters;
#[cfg(test)]
pub(in crate::canvas_wgpu) use parameters::ProbeRow;
pub(in crate::canvas_wgpu) use plan::{EnvironmentProbeInputs, EnvironmentProbePlan};
pub(super) use state::ProbeState;

#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu) use scene_plan::SceneProbeInputs;
