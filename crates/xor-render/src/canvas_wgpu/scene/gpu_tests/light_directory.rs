//! 一次实际GPU综合：生产FS/图像、完整Dense回退、提交取消与最后owner分别观察。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    canvas_scene::{CanvasGizmoMode, CanvasProjection, EnvironmentMode},
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput},
    production::{RenderAssetSnapshot, SceneMsaaMode, SpecularAaMode},
};
use std::sync::Arc;
use xor_gpu::GpuContext;
mod capture;
mod consumers;
mod families;
mod fixture;
mod inspection;
mod lifecycle;
mod numerical;
mod routing;

#[test]
#[ignore = "真实GPU：Root统一执行；不以目录计数宣称GPU时间或建筑验收通过"]
fn e76_production_xyz_word_directory_preserves_hdr_overflow_and_actual_owners() {
    let context = super::shared_surface::fixture::context(false);
    numerical::boundaries(&context);
    let payload = super::normal_moments::producer::cook(false);
    routing::explicit_only(&context, &payload);
    consumers::words(&context, &payload);
    families::all(&context, &payload);
    lifecycle::versions(&context, &payload);
    consumers::attributes(&payload);
}
