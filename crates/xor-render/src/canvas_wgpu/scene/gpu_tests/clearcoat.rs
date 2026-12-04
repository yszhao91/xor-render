//! 唯一真实消费者/闭包/寿命综合；物理f64参考由clearcoat_reference独立负责。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderCanvasProfile, RenderCanvasRequest},
    canvas_scene::{CanvasSceneSnapshot, EnvironmentMode},
    canvas_wgpu::{CanvasRenderError, WgpuCanvasAttachments},
    production::{ProductionRendererConfig, RenderAssetSnapshot, SceneMsaaMode, SpecularAaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod consumers;
pub(in crate::canvas_wgpu::scene::gpu_tests) mod data;
mod lifecycle;
const EXTENT: [u32; 2] = [48, 48];
fn record(label: &str, value: serde_json::Value) {
    super::image::save(label, "json", &serde_json::to_vec_pretty(&value).unwrap());
}
#[test]
#[ignore = "真实GPU；Root集中验证，不以CPU/Naga证明画质或性能"]
fn e75_clearcoat_dual_statistics_actual_consumers_and_atomic_lifecycle() {
    let payload = super::normal_moments::producer::cook(false);
    let context = super::shared_surface::fixture::context(false);
    consumers::storage(&context, &payload);
    consumers::ibl(&context, &payload);
    lifecycle::check(&context, &payload);
    let attributes = super::shared_surface::fixture::context(true);
    consumers::attributes(&attributes, &payload);
}
