//! 真实公开M1生产链的Reverse-Z/NPOT/条带及命令资源寿命合同；不宣称M2完成。
use super::*;
use crate::canvas::{CanvasAuxiliaryOutputs, RenderViewCamera};
use crate::canvas_scene::{CanvasGizmoMode, CanvasProjection, CanvasSceneCamera, EnvironmentMode};
use crate::production::RenderAssetSnapshot;
use std::sync::Arc;
use xor_gpu::GpuContext;

use super::occlusion_producer::readback;
use super::scene_msaa::fixture::{encode, Capture};

mod contract;
mod fixture;
mod observation;
mod oracle;
