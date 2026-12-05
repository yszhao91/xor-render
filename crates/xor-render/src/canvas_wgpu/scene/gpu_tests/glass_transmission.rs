//! 单层实际背景/厚度/采样/覆盖、完整族与最后owner的唯一集中GPU合同。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, EnvironmentMode},
    canvas_wgpu::{
        CanvasRenderError, WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput,
    },
    production::{
        RenderAlphaMode, RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip, SceneMsaaMode,
        SpecularAaMode,
    },
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod capture;
mod families;
pub(super) mod fixture;
mod fog;
mod lifecycle;
mod lighting;
mod values;
mod views;
const EXTENT: [u32; 2] = [47, 35];
#[test]
#[ignore = "实际GPU；唯一主线程集中运行，未运行不宣称光学品质或性能"]
fn e78_real_background_transmission_volume_and_owner_contract() {
    let context = super::shared_surface::fixture::context(false);
    values::optical(&context);
    values::families(&context);
    values::multiview_and_attributes(&context);
}
#[test]
#[ignore = "实际GPU；只运行失败寿命域，不重复已成功光学四族/视图图像"]
fn e78_glass_no_render_cancel_budget_and_final_owner_contract() {
    let context = super::shared_surface::fixture::context(false);
    lifecycle::check(&context);
}
