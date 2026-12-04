//! 内置固定程序前置准备的单一综合合同；只由Root整批在真实设备执行。
use super::cascaded_shadows::fixture as f;
use super::*;
use crate::production::{DirectionalShadowMode, RenderAssetSnapshot};
use std::sync::Arc;
use xor_gpu::GpuContext;

mod atomic;
mod budget;
mod contracts;
mod evidence;
mod fixture;
mod lifecycle;
mod owners;
mod programs;

#[path = "program_preparation/required_visible_surface.rs"]
mod required_visible_surface;
