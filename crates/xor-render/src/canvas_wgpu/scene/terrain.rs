//! GeoMip共享原LOD/间接绘制；只有冷目录建来源，不另建Scene权威。
pub(in crate::canvas_wgpu::scene) mod bindings;
pub(in crate::canvas_wgpu::scene) mod catalog;
pub(in crate::canvas_wgpu::scene) mod control;
mod encoding;
pub(in crate::canvas_wgpu::scene) mod geometry;
mod graph;
pub(in crate::canvas_wgpu::scene) mod layout;
mod programs;
mod resources;
pub(in crate::canvas_wgpu::scene) mod surface_normals;
pub(in crate::canvas_wgpu::scene) mod validation;
pub(in crate::canvas_wgpu::scene) use programs::TerrainPrograms;
pub(in crate::canvas_wgpu::scene) use resources::{TerrainResourcePlan, TerrainVisibility};

#[cfg(test)]
mod observation;
