//! 同页兼容命令的冷目录与全活版本纯准入；实际GPU资源和执行由独立叶持有。
mod bindings;
mod catalog;
mod compute;
mod execution;
mod layout;
mod memory;
mod params;
mod plan;
mod program_cache;
mod raster;
mod resources;

pub(in crate::canvas_wgpu::scene) use compute::DrawCountProgram;
pub(in crate::canvas_wgpu::scene) use program_cache::DrawCountProgramCache;
pub(in crate::canvas_wgpu::scene) use resources::GpuDrawCount;

#[cfg(test)]
mod observation;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use observation::DrawCountProgramSnapshot;

pub(in crate::canvas_wgpu::scene) use catalog::{
    DrawCountCatalog, DrawCountRoute, DrawCountSourceKind, inspect_actual_routes,
};
pub(in crate::canvas_wgpu::scene) use layout::{
    DrawCountLayout, DrawCountParams, DrawCountScanStage,
};
pub(in crate::canvas_wgpu::scene) use plan::AdmittedDrawCountPlan;

#[cfg(test)]
mod shader_tests;
#[cfg(test)]
mod tests;
