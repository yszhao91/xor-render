//! 公开Canvas实际LOD选择、原source间接域、图像及整帧拒绝；不测试CPU模拟Shader。
use super::target_budget::{probe, support as frame};
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera, EnvironmentMode};
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::{
    RenderAssetSnapshot, RenderMeshAsset, RenderMeshLodChain, RenderMeshLodLevel, RenderMeshVertex,
    RenderSubmesh,
};
mod admission;
mod boundary;
mod capture;
pub(super) mod fixture;
mod hysteresis;
mod lifecycle;
mod oracle;
mod performance;
mod selection;
