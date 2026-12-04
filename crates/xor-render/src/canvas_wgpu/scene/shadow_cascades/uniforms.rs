//! 两种Uniform共享安全owner机制；CSM与selector的角色/容量由纯布局固定。
mod allocation;
mod layout;
mod owned;
mod refs;

pub(in crate::canvas_wgpu::scene) use layout::{ShadowUniformKind, ShadowUniformLayout};
pub(in crate::canvas_wgpu::scene) use owned::{ShadowUniformPlan, ShadowUniforms};
pub(in crate::canvas_wgpu::scene) use refs::{
    ShadowUniformBindingSnapshot, ShadowUniformLayoutRef, ShadowUniformRef,
};
