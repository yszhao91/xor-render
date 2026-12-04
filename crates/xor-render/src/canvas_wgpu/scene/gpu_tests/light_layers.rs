//! E51三项合并实际GPU合同；只新增语义，不循环旧GPU/性能矩阵。
use super::*;
use crate::{
    canvas_scene::{
        CanvasInstanceDelta, CanvasInstanceUpdate, CanvasLayerMask, CanvasLightKind,
        CanvasProjection, CanvasSceneLight,
    },
    production::{RenderAlphaMode, RenderAssetSnapshot},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod all_paths;
mod attributes_probe;
mod clusters;
mod fixture;
mod lifecycle;
mod observation;
mod shadow;
mod uniform_probe;
