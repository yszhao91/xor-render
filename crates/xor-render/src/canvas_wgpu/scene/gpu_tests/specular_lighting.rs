//! E77唯一GPU闭包：真参数参考/四族/两图/Surface/Count/IBL/多view/拒绝/取消owner。
use super::*;
use crate::{
    canvas::CanvasAuxiliaryOutputs,
    canvas_scene::{CanvasLightKind, CanvasSceneLight, EnvironmentMode},
    canvas_wgpu::{
        CanvasRenderError, WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput,
    },
    production::{
        RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip, SceneMsaaMode, SpecularAaMode,
    },
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod capture;
mod data;
mod lifecycle;
mod oracle;
mod reference;
mod routes;
const EXTENT: [u32; 2] = [48, 48];
#[test]
#[ignore = "真实GPU；Root集中执行，未测不宣称画质或效率"]
fn e77_specular_textures_actual_families_routes_and_atomic_lifecycle() {
    let payload = super::normal_moments::producer::cook(true);
    let context = super::shared_surface::fixture::context(false);
    assert!(
        context
            .device()
            .limits()
            .max_sampled_textures_per_shader_stage
            >= 18
    );
    reference::check(&context, &payload);
    routes::storage(&context, &payload);
    routes::ibl(&context, &payload);
    lifecycle::check(&context, &payload);
    let attributes = super::shared_surface::fixture::context(true);
    routes::attributes(&attributes, &payload);
    let weak = super::shared_surface::fixture::context_with_sampled_limit(false, 16);
    lifecycle::weak(&weak, &payload);
}
