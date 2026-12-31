//! 动态节点/八影响Compute、保守边界和同提交历史；不拥有第二动画播放器。
mod abi;
mod bounds;
mod bounds_bridge;
mod bridge;
pub(in crate::canvas_wgpu::scene) mod budget;
mod catalog;
mod cold_budget;
mod commit;
mod editor_guides;
mod execution;
mod graph;
pub(in crate::canvas_wgpu::scene) mod history;
mod math;
mod morph;
pub(in crate::canvas_wgpu::scene) mod owners;
mod page;
mod plan;
mod pose;
mod program;
mod state;
#[cfg(test)]
mod tests;
mod updates;
pub(in crate::canvas_wgpu::scene) use catalog::SkinningSources;
pub(in crate::canvas_wgpu::scene) use program::SkinningProgram;
pub(in crate::canvas_wgpu::scene) use state::SkinningState;

#[cfg(test)]
mod test_support;

pub(in crate::canvas_wgpu) use plan::SkinningFramePlan;
