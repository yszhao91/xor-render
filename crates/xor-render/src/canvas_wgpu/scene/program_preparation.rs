//! 内置固定程序的需求、候选与发布；不引入逐材质PSO或第二套Shader资产系统。
mod author_capacity;
mod budget;
mod compilation;
mod compute;
mod count;
#[cfg(feature = "gpu-diagnostics")]
mod diagnostics;
mod local_shadows;
mod observations;
mod publishing;
mod required_direct;
mod required_programs;
mod required_surface;
mod selection;
mod staging;
pub(super) use budget::ProgramBudget;

pub(in crate::canvas_wgpu) use compilation::{checked_async, checked_profiled_async};

mod types;
pub(in crate::canvas_wgpu) use types::{SceneProgramDemand, SceneProgramPlan};

#[cfg(test)]
pub(super) use compilation::inject_validation_fault;

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) mod test_observation;
