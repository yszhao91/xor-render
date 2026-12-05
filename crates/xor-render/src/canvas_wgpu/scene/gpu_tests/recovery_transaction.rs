//! 权威取消恢复的实际生产GPU事务、空基线、身份与预算合同。
use super::target_budget::support as frame;
use super::*;
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError};
use crate::production::RenderAssetSnapshot;

mod cancellation;
mod capacity;
mod invalid_source;
mod lighting_lifetime;
mod many_textures;
mod namespace;
mod raw;
mod state;
mod support;
mod visibility_capacity;
