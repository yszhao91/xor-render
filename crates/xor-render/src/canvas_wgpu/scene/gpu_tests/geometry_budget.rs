//! 共享VB/IB的真实多宿主、取消恢复与NoRender复制寿命；显式执行后才算设备证据。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::RenderAssetSnapshot;
mod frames;
mod recovery;
mod support;
