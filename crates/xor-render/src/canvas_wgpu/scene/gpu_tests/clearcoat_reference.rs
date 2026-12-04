//! 固定Khronos薄层公式的独立f64参考，实际主图比对不复用生产BRDF/Shader。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera,
        CanvasSceneLight, EnvironmentMode,
    },
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput},
    production::{
        RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh, RenderTextureAsset,
        RenderTextureMip,
    },
};
use std::sync::Arc;
use xor_asset::{ClearcoatParameters, MaterialClearcoatTextures};
use xor_gpu::GpuContext;
mod capture;
mod fixture;
mod furnace;
mod numerics;
mod oracle;
const EXTENT: [u32; 2] = [32, 32];

#[test]
#[ignore = "真实GPU；独立f64薄层/通道/双法线与原16F量化对照"]
fn e75_clearcoat_actual_hdr_matches_independent_khronos_layer_reference() {
    let context = super::shared_surface::fixture::context(false);
    assert_ne!(
        context.adapter().get_info().device_type,
        wgpu::DeviceType::Cpu
    );
    numerics::verify(&context);
}
