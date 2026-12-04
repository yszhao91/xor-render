//! 真实闭合Context的场景4×MSAA合同；只由统一验收显式执行。
use super::*;
use crate::production::{SceneMsaaMode, SpatialAaMode};
use std::sync::Arc;
use xor_gpu::GpuContext;

pub(super) mod fixture;
mod lifetime;
mod origin;
mod quality;
mod raster;
mod sampled_mask;
mod views;
