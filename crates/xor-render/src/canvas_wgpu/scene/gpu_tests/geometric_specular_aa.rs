//! 单一真实GPU品质合同；高分辨率未过滤生产图为独立有限参考，不推导FPS。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{
        CanvasGizmoMode, CanvasLayerMask, CanvasLightKind, CanvasProjection, CanvasSceneCamera,
        CanvasSceneLight, EnvironmentMode,
    },
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput},
    production::{
        RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh, SceneMsaaMode,
        SpecularAaMode, SpecularAaSettings,
    },
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod capture;
mod compatibility;
mod fixture;
mod lighting;
mod oracle;
mod quality;

const EXTENT: [u32; 2] = [48, 48];
const SCALE: u32 = 8;

fn json(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}

#[test]
#[ignore = "需要真实GPU；Root整批集中验收，不作为CPU能力证明"]
fn production_geometric_specular_aa_matches_bounded_roughness_and_high_sample_reference() {
    let context = super::shared_surface::fixture::context(false);
    quality::verify(&context);
    compatibility::verify(&context);
    lighting::verify(&context);
    // 真实requestedDevice Storage0，验证Attributes沿同一个fs/Surface算法。
    let attributes = super::shared_surface::fixture::context(true);
    compatibility::attributes(&attributes);
}
