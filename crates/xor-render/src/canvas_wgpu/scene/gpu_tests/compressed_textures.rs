//! E54唯一合并实际GPU合同；独立解块参考与作者失真分开记录。
use super::*;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneLight, EnvironmentMode},
    production::*,
};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuInstance};
mod budget;
mod contract;
mod data;
mod fixture;
mod lifetime;
mod owners;
mod payload;
mod reference;
mod sampling;
mod texel_probe;
