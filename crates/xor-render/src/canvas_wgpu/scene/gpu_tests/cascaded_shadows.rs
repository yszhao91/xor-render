//! 两个有界真实CSM综合合同；预算/取消生命周期由Root独立第三合同闭合。
use super::*;
use crate::canvas::RenderViewCamera;
use crate::canvas_scene::{CanvasLayerMask, CanvasShadowCasterPolicy};
use crate::production::{DirectionalShadowMode, RenderAssetSnapshot};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod cache;
pub(super) mod fixture;
pub(super) mod observation;
mod receiver;
mod routing;
