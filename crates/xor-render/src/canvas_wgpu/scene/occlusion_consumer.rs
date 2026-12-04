//! M2读取当前M1金字塔，只替换实际可见性Count的候选判断；不复用相机集作为Shadow。
mod bindings;
mod frame;
mod graph;
mod params;
mod program;
pub(in crate::canvas_wgpu::scene) use bindings::OcclusionQueryBinding;
pub(in crate::canvas_wgpu::scene) use frame::{OcclusionConsumerPlan, OcclusionConsumerState};
pub(in crate::canvas_wgpu::scene) use program::OcclusionQueryPrograms;
#[cfg(test)]
mod tests;
