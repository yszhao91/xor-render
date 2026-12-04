//! 批范围访问与初始化证明；具体几何、recipe职责分叶实现。
mod coverage;
mod plan;
mod recipe;
mod types;

pub(in crate::canvas_wgpu::scene::environment) use plan::plan_access;
pub(in crate::canvas_wgpu::scene::environment) use types::{
    AccessRole, BatchAccessPlan, InitializationProof, ResourceAccess,
};
