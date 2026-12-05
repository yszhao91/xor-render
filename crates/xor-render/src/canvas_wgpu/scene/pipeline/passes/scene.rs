//! 主表面变体沿同一反向相机深度；透明排序/Blend状态保持原合同。
use super::super::super::targets::HDR_FORMAT;
use super::render_pipeline::render_pipeline_with_constants;
use super::{camera_depth_state, vertex_buffers};

#[allow(clippy::too_many_arguments)]
pub(in crate::canvas_wgpu::scene) fn scene_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    primitive: wgpu::PrimitiveState,
    visible: bool,
    preview_ambient: Option<bool>,
    transparent: bool,
    sample_count: u32,
    contour_mask: u8,
) -> wgpu::RenderPipeline {
    // 透明只测试相机反向深度，禁止写深度阻断后续透明层。
    let depth = camera_depth_state(!transparent);
    let constants = (contour_mask != 0).then_some(("AUTHOR_CONTOUR_MASK", f64::from(contour_mask)));
    render_pipeline_with_constants(
        device,
        label,
        shader,
        layout,
        if visible {
            "vs_scene_visible"
        } else {
            "vs_scene"
        },
        Some("fs_scene"),
        &vertex_buffers(device),
        Some(HDR_FORMAT),
        Some(depth),
        primitive,
        preview_ambient,
        transparent.then_some(wgpu::BlendState::ALPHA_BLENDING),
        sample_count,
        constants.as_slice(),
    )
}
