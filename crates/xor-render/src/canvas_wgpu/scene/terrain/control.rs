//! 独立控制纹理的同源准入/租约；高度与细法线仍由原terrain owner负责。
mod bindings;
mod graph;
mod pages;
mod planning;
mod resources;
mod source;
mod validation;
pub(in crate::canvas_wgpu::scene) use bindings::{entry, layout_entry};
pub(in crate::canvas_wgpu::scene) use graph::current;
pub(in crate::canvas_wgpu) use graph::{combine, ControlGraphEntry};
pub(in crate::canvas_wgpu::scene) use planning::{ControlPlan, ControlRequest};
pub(in crate::canvas_wgpu::scene) use resources::ControlTextureOwner;
pub(in crate::canvas_wgpu::scene) use source::{binding_key, ControlSourceKey};
pub(in crate::canvas_wgpu::scene) use validation::validate_assets;

#[cfg(test)]
#[path = "control/tests.rs"]
mod tests;
