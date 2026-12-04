//! 纯反馈三角变体沿原Scene程序事务懒创建；只写HDR颜色，测试但不写相机深度。
use super::{
    ScenePipelines,
    passes::{camera_depth_state, render_pipeline, vertex_buffers},
};
pub(in crate::canvas_wgpu::scene) fn create(
    device: &wgpu::Device,
    p: &ScenePipelines,
) -> wgpu::RenderPipeline {
    render_pipeline(
        device,
        "Xor interaction face feedback",
        &p.shader,
        &p.scene_layout,
        "vs_highlight",
        Some("fs_feedback_face"),
        &vertex_buffers(device),
        Some(super::super::targets::HDR_FORMAT),
        Some(camera_depth_state(false)),
        wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        None,
        Some(wgpu::BlendState::ALPHA_BLENDING),
        p.surface_sample_count(),
    )
}
