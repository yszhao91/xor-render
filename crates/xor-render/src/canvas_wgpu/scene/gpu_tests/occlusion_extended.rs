//! M1独立GPU扩展候选；未注册/运行，不代表public Canvas桥或M2正确性完成。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera};
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::occlusion::*};
use crate::production::{RenderAlphaMode, RenderAssetSnapshot};
use std::collections::BTreeSet;

mod capture;
mod empty;
mod encoding;
mod evidence;
mod fixture;
mod geometry;
mod mutations;
mod oracle;
mod preparation;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod public_observation;
mod readback;
mod selection;
mod views;
