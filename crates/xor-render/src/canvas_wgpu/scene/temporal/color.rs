//! 与刚体previous同一提交者的不可变HDR颜色历史；不另建participant或Scene权威。
mod abi;
mod bindings;
mod budget;
mod capture;
mod integration;
mod owner;
mod participant;
mod plan;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu::scene) use bindings::TemporalColorBindingsSnapshot;
pub(super) use capture::encode as encode_color_capture;
pub(super) use owner::{ColorCandidate, ColorSnapshot};
pub(super) use participant::prepare as prepare_color;
pub(super) use plan::TemporalColorPlan;

/// 来自同次未来冷/稀疏计划的颜色修订摘要，不能逐帧遍历或hash全部资产。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct TemporalColorInputs {
    pub host_extent: [u32; 2],
    pub shading_changed: bool,
}
