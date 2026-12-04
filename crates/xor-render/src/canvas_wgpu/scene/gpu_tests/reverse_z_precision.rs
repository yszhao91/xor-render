//! 真实生产相机深度与独立标准Depth32Float量化参考。
use super::shared_surface as surface;
use super::*;
use crate::{
    canvas::RenderViewCamera,
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasProjection, CanvasSceneCamera, EnvironmentMode,
    },
    canvas_wgpu::CanvasDepthConvention,
    production::SceneMsaaMode,
};
mod fixture;
mod precision;
mod standard_probe;
