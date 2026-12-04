//! M1真实深度/HZB专项；仅验证生产者，不证明M2查询无误剔除。
use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::occlusion::*};
mod imaging;
mod lifetime;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod readback;
mod support;
