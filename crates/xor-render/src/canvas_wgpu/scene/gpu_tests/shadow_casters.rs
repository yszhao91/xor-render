//! 两个实际GPU合并合同；独立caster/直接降级与主链隐藏隔离分开观察。
use super::*;
use crate::canvas::RenderViewCamera;
use crate::canvas_scene::{CanvasLayerMask, CanvasShadowCasterPolicy};
use crate::production::{RenderAlphaMode, RenderAssetSnapshot};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod fixture;
mod lifecycle;
mod main_isolation;
mod observation;
mod selection;
