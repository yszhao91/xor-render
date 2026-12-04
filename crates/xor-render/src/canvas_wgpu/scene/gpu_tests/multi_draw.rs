//! 闭合设备域的真实多绘制提交验收；仅整批验收显式执行，不冒称硬件调用或FPS。
use super::*;
use crate::production::{RenderAssetSnapshot, SceneMsaaMode};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};

mod contracts;
mod fixture;
mod lifetime;
