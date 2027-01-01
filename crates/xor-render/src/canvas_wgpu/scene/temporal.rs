//! 同一提交封套的不可变刚体历史；编码候选不等于已提交上一帧。
mod abi;
mod bindings;
mod budget;
mod capture;
mod color;
mod execution;
mod hlod;
mod integration;
mod participant;
mod plan;
mod snapshot;
#[cfg(test)]
mod tests;
mod view_key;

pub(in crate::canvas_wgpu::scene) use bindings::TemporalBindingsSnapshot;
pub(in crate::canvas_wgpu) use capture::TemporalCaptureProgram;
pub(in crate::canvas_wgpu) use color::TemporalColorInputs;
pub(in crate::canvas_wgpu::scene) use color::{
    cloud_reconstruction, TemporalColorBindingsSnapshot,
};
pub(in crate::canvas_wgpu) use plan::{SceneTemporalPlan, TemporalFrameInputs};
pub(in crate::canvas_wgpu::scene) use snapshot::TemporalState;
