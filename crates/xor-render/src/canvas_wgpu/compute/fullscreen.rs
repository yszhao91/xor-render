//! 有限有界全屏Pass作者任务；复用原资源、图、池、提交与读回Owner。
mod draws;
mod encoding;
mod graph;
mod graphics_types;
mod owner;
mod plan;
pub(in crate::canvas_wgpu) mod program;
pub(in crate::canvas_wgpu) mod scene_post;
mod shape;
mod types;
mod vertex;
pub use graphics_types::*;
pub use owner::{
    FullscreenExecutionPlan, GraphicsExecutionPlan, PreparedFullscreenProgram,
    PreparedGraphicsProgram,
};
pub use types::{FullscreenPassRequest, FullscreenProgramRequest, FullscreenSequenceRequest};

#[cfg(test)]
pub(in crate::canvas_wgpu::compute) mod test_access;
