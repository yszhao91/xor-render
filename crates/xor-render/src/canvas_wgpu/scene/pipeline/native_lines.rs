//! 原Scene Main管线的显式native变体；只由同一程序事务获准后懒创建。
use super::ScenePipelines;
use super::passes::{camera_depth_state, render_pipeline, vertex_buffers};
pub(in crate::canvas_wgpu::scene) fn create(
    device: &wgpu::Device,
    p: &ScenePipelines,
) -> wgpu::RenderPipeline {
    render_pipeline(
        device,
        "Xor authored native LineList",
        &p.shader,
        &p.scene_layout,
        "vs_scene",
        Some("fs_authored_line"),
        &vertex_buffers(device),
        Some(super::super::targets::HDR_FORMAT),
        Some(camera_depth_state(true)),
        wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        None,
        None,
        p.surface_sample_count(),
    )
}
