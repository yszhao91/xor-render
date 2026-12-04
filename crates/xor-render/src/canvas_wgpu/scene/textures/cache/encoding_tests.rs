//! CPU合并合同装配；没有实际GPU声明。
use super::super::{TextureCache, TextureDeviceProfile, TexturePolicies};
use super::{test_fixtures, *};
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::*,
};
use test_fixtures::limits;
mod admission;
mod cow;
use admission::native_snapshot;
