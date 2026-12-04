//! E52合并真实GPU合同；独立作者裁尾GPU严格参考与原Full采样域/精度观察。
use super::*;
use crate::{
    canvas_scene::{CanvasLightKind, CanvasSceneLight, EnvironmentMode},
    production::{
        MaterialTextureResidencyPolicy, RenderAlphaMode, RenderAssetSnapshot, RenderTextureAsset,
        RenderTextureMip,
    },
};
use std::{sync::Arc, time::Duration};
use xor_gpu::GpuContext;
mod data;
mod diagnostic;
mod fixture;
mod lifecycle;
mod owners;
pub(super) mod payload;
mod precision;
mod reference;
pub(super) mod sampling_probe;
mod surfaces;
