//! 同一EnvironmentState内的Charlie派生；只读真实已完成active源，不创建第二资产。
mod batch;
mod bindings;
pub(in crate::canvas_wgpu::scene) mod demand;
mod encoding;
mod energy;
mod graph;
mod graph_frame;
mod owner;
mod plan;
mod programs;
mod recipes;
mod scene_plan;
mod state;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu) use bindings::SheenEnvironmentBindingSnapshot;
pub(in crate::canvas_wgpu) use encoding::SheenCookExecution;
pub(in crate::canvas_wgpu) use graph::SheenGraphTexture;
pub(in crate::canvas_wgpu) use plan::SheenEnvironmentPlan;
pub(in crate::canvas_wgpu) use programs::PreparedSheenPrograms;
pub(in crate::canvas_wgpu) use scene_plan::SceneSheenPlan;
pub(super) use state::SheenState;
