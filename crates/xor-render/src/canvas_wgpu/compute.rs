//! 同Context的作者Compute；程序、资源、图与提交只借原Host Owner。
mod encoding;
mod execution;
mod fullscreen;
pub(in crate::canvas_wgpu) use fullscreen::scene_post::{
    prepare_scene_post_program, validate_scene_post_inputs,
};
pub use fullscreen::{
    FullscreenExecutionPlan, FullscreenPassRequest, FullscreenProgramRequest,
    FullscreenSequenceRequest, GraphicsCompare, GraphicsDepthState, GraphicsDraw, GraphicsDrawKind,
    GraphicsExecutionPlan, GraphicsIndexFormat, GraphicsPassRequest, GraphicsProgramRequest,
    GraphicsSequenceRequest, GraphicsVertexAttribute, GraphicsVertexBinding, GraphicsVertexFormat,
    GraphicsVertexLayout, PreparedFullscreenProgram, PreparedGraphicsProgram,
};
mod error;
mod frame_graph;
#[cfg(test)]
mod gpu_tests;
mod images;
mod layout;
mod owner;
mod plan;
mod program;
mod readback;
mod request;
mod submission;
mod types;
pub use error::ComputeError;
pub use owner::{
    ComputeExecutionPlan, ComputeReadback, ComputeReadbackBuffer, ComputeReadbackTexture,
    ComputeTicket, PreparedComputeProgram,
};
pub use types::{
    ComputeAddressMode, ComputeBinding, ComputeBindingResource, ComputeBufferInput,
    ComputeBufferKind, ComputeDispatchRequest, ComputeFilterMode, ComputeProgramRequest,
    ComputeReadRange, ComputeSamplerInput, ComputeTextureDimension, ComputeTextureFormat,
    ComputeTextureInput, ComputeTextureReadRange, ComputeTextureView, ComputeTextureViewDimension,
    ShaderResourceInputs,
};
