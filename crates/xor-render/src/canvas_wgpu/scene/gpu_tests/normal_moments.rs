//! 真实PNG冷产线、实际主图/Surface与独立有限参考；近似核不冒充GGX精确卷积。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera,
        CanvasSceneLight, EnvironmentMode,
    },
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput},
    production::{
        MaterialTextureResidencyPolicy, RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex,
        RenderNormalMomentAsset, RenderSubmesh, RenderTextureAsset, RenderTextureMip,
        SceneMsaaMode, SpecularAaMode, SpecularAaSettings, TextureUvTransform,
    },
};
use std::sync::Arc;
use xor_gpu::GpuContext;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod capture;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod fixture;
mod lighting;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod oracle;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod producer;
mod verify;
const EXTENT: [u32; 2] = [48, 48];
const SCALE: u32 = 8;

fn json(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}

#[test]
#[ignore = "真实GPU；Root统一新合同验收，未运行不宣称画质或性能通过"]
fn production_normal_moments_preserve_author_frames_and_bound_actual_roughness() {
    let payload = producer::cook(false);
    let constant = producer::cook(true);
    let context = super::shared_surface::fixture::context(false);
    verify::values(&context, &payload);
    verify::compatibility(&context, &payload, &constant);
    lighting::lighting(&context, &payload);
    lighting::high_sample(&context, &payload);
    let attributes = super::shared_surface::fixture::context(true);
    verify::attributes(&attributes, &payload);
}
