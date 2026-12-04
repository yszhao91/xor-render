//! E55唯一实际GPU综合：真实Cook/12/v5消费与独立手写黄金，不重复压缩性能矩阵。
use super::*;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneLight, EnvironmentMode},
    production::*,
};
use std::sync::Arc;
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe, TextureNormalY};
use xor_gpu::GpuContext;

mod admission;
mod contract;
mod data;
mod fixture;
mod golden;
mod ledgers;
mod observation;
mod producer;
mod texel_probe;
