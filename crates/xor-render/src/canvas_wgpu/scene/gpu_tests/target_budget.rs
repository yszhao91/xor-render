//! 生产帧附件的容量、黑纹理、拒绝原子性与实际编码读者寿命合同。
use super::*;
use crate::canvas_wgpu::{uploads::FrameUploadPool, CanvasRenderError};
use crate::production::RenderAssetSnapshot;

mod admission;
mod black;
mod frames;
mod guards;
mod no_render;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod probe;
mod quality;
mod state;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod support;
