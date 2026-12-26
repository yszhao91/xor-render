//! 真实候选HDR品质合同：独立高分辨率栅格、逐view隔离与最近样本Reactive。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate, CanvasLayerMask,
        CanvasProjection, CanvasSceneCamera, EnvironmentMode,
    },
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput},
    production::{
        MaterialTextureSamplers, RenderAlphaMode, RenderAssetSnapshot, RenderMaterialSurface,
        RenderMeshAsset, RenderMeshVertex, RenderSubmesh, RenderTextureAsset, RenderTextureMip,
        SceneMsaaMode, TemporalAaMode, TextureMagFilter, TextureMinFilter,
        TextureSamplerDescriptor,
    },
};
use std::sync::Arc;
use xor_gpu::{GpuContext, GpuFrameEncoder};
mod bounce;
mod capture;
mod evidence;
mod fixture;
mod foliage;
mod geometry;
mod movement;
mod oracle;
mod quality;
mod reactive;
mod ssil;

const EXTENT: [u32; 2] = [96, 48];
const SCALE: u32 = 8;
