//! 原高度网格派生的表面细法线；不增加作者资产或第二高度来源。
mod bindings;
pub(in crate::canvas_wgpu::scene) mod limits;
mod planning;
mod resources;
mod source;
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu::scene) use bindings::{entries, layout_entries};
pub(in crate::canvas_wgpu) use planning::NormalPlan;
pub(in crate::canvas_wgpu::scene) use planning::{NormalCommit, NormalRequest};
pub(in crate::canvas_wgpu::scene) use resources::{NormalBindingOwner, NormalTextureOwner};
pub(in crate::canvas_wgpu::scene) use source::invalid;
pub(in crate::canvas_wgpu::scene) use source::requires_fine_normal;
pub(in crate::canvas_wgpu::scene) use source::transform;
pub(in crate::canvas_wgpu::scene) use source::{NormalBindingKey, NormalSourceKey};

pub(in crate::canvas_wgpu::scene) use source::{
    SURFACE_UNIFORM_BYTES, SURFACE_VERSION, SurfaceTransform,
};
