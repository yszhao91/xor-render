//! 区域 f64 源的两项真实GPU合同；不证明全世界跨度或自动逐view原点。
use super::shared_surface as surface;
use super::*;
use crate::{
    canvas::{CanvasVisibilityDistance, RenderViewCamera},
    canvas_scene::{CanvasLightKind, CanvasSceneLight},
    canvas_world::{CanvasWorldFrame, CanvasWorldSceneSnapshot},
    production::{DirectionalShadowMode, RenderAssetSnapshot, SceneMsaaMode},
};
use std::sync::Arc;
mod evidence;
mod lifecycle;
mod lighting;
mod microscope;
mod mode;
mod reconstruction;
mod support;
mod tiles;
mod values;

const ORIGIN: [f64; 3] = [100_000.0, -100_000.0, 100_000.0];
