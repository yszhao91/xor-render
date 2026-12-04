//! 整帧公开render准入；不能用手工producer调用证明资产/Scene事务原子性。
mod admission;
mod no_render;
mod recovery;
mod support;
use super::*;
use super::{asset_admission as state, resident_texture, target_budget::support as frame};
use crate::canvas_scene::CanvasSceneChangeLog;
use crate::{canvas_wgpu::CanvasRenderError, production::RenderAssetSnapshot};
