//! 真Texture复用及旧读者/取消合同；由root统一显式执行，不代替设备成本测量。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::{RenderAssetSnapshot, SceneMsaaMode};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod lifecycle;
mod retirement;
mod support;
