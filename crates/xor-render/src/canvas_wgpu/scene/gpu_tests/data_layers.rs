//! E49完整整数层ABI、所有消费入口及取消/恢复的最小实际GPU合同。
use super::*;
use crate::{canvas_scene::CanvasLayerMask, production::RenderAssetSnapshot};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

mod compute;
mod compute_delta;
mod compute_observation;
mod depth;
pub(super) mod fixture;
mod lifecycle;
mod lifecycle_history;
mod lifecycle_support;
mod lifecycle_versions;
mod raster;
mod raster_delta;
mod shadow;
