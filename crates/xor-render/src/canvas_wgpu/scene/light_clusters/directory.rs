//! 联合XYZ目录的容量与真实Compute程序；不改变灯行或原视图160B参数。
mod encoding;
mod layout;
mod parameters;
mod program;
mod resources;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_graph;

pub(in crate::canvas_wgpu::scene) use encoding::DirectoryStage;
pub(in crate::canvas_wgpu::scene) use layout::{DirectoryLayout, ScanLevel};
pub(in crate::canvas_wgpu::scene) use parameters::DirectoryParams;
pub(in crate::canvas_wgpu::scene) use program::DirectoryProgram;
pub(in crate::canvas_wgpu::scene) use resources::DirectoryResources;

pub(in crate::canvas_wgpu::scene) const WORKGROUP: u32 = 64;
pub(in crate::canvas_wgpu::scene) const PARAM_BYTES: u64 = 64;
pub(in crate::canvas_wgpu::scene) const PIPELINE_COUNT: u32 = 4;
