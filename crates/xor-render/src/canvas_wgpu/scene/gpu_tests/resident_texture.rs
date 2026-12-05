//! 常驻材质纹理全部活版本的真实生产GPU、拒绝和最后读者寿命合同。
use super::target_budget::{probe, support as frame};
use super::*;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, uploads::FrameUploadPool, CanvasRenderError,
};
use crate::production::{RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip};

pub(in crate::canvas_wgpu::scene::gpu_tests) type TextureOwner = (wgpu::Texture, ResourceLease);
const BASELINE: u64 = 268;
const EXTENT: [u32; 2] = [64, 64];

mod admission;
mod aliases;
mod baseline;
mod cancellation;
mod cycles;
mod deletion;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod fixtures;
mod mips;
mod no_render;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod raw;
mod readers;
mod sampling;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod state;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod support;
