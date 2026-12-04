//! Point/Spot标准深度与原caster资源；Root仍承担同一Scene事务协调。
mod allocation;
mod execution;
mod geometry;
#[cfg(test)]
mod observation;
mod owner;
mod plan;
mod program;
mod projection;
mod raster;
pub(in crate::canvas_wgpu::scene) mod shader;
mod state;
#[cfg(test)]
mod tests;
mod types;
pub(in crate::canvas_wgpu::scene) use owner::LocalShadowLightingSnapshot;
pub(in crate::canvas_wgpu) use plan::{LocalShadowFrameInputs, LocalShadowFramePlan};
pub(in crate::canvas_wgpu::scene) use program::{LocalShadowProgram, LocalShadowProgramStage};
pub(in crate::canvas_wgpu) use state::LocalShadowState;
