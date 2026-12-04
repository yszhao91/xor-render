//! 正式Service→Canvas→实际GPU专项；离屏公共入口，不冒称原生窗口或性能验收。
use super::super::*;
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::{EnvironmentPreparationGpuOutputs, WgpuCanvasRenderer},
    production::{EnvironmentUpdatePolicy, RenderEnvironmentAsset},
};

mod collision;
mod equivalent;
mod frame;
mod readback;
mod source;
mod support;
mod transactions;
