//! 相机主图/边线与标准Shadow分域装配，不共享含混的depth_state。
mod background;
mod camera_depth;
#[cfg(test)]
mod depth_tests;
mod edges;
mod render_pipeline;
mod scene;
mod shadow;
mod shadow_depth;
mod vertex_layout;

pub(in crate::canvas_wgpu::scene) use background::background_pipeline;
pub(super) use background::sky_pipeline;
pub(in crate::canvas_wgpu::scene) use camera_depth::{camera_depth_state, CAMERA_DEPTH_CLEAR};
pub(in crate::canvas_wgpu::scene) use edges::edge_pipeline;
pub(in crate::canvas_wgpu::scene) use render_pipeline::render_pipeline;
pub(in crate::canvas_wgpu::scene) use scene::scene_pipeline;
pub(in crate::canvas_wgpu::scene) use shadow::shadow_pipeline;
use shadow_depth::shadow_depth_state;
pub(in crate::canvas_wgpu::scene) use vertex_layout::{
    position_layout, surface_buffers, vertex_buffers,
};
