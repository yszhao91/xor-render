//! 共面边线测试反向相机深度但不写入；LineList深度bias固定为0。
use super::super::super::targets::HDR_FORMAT;
use super::{camera_depth_state, render_pipeline, vertex_buffers};

pub(in crate::canvas_wgpu::scene) fn edge_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    fragment_entry: &str,
    visible: bool,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    render_pipeline(
        device,
        label,
        shader,
        layout,
        if visible {
            "vs_scene_visible"
        } else {
            match fragment_entry {
                "fs_edge_owner" => "vs_edge_owner",
                "fs_highlight_edge_owner" => "vs_highlight_edge_owner",
                entry if entry.starts_with("fs_highlight_edge") => "vs_highlight",
                _ => "vs_scene",
            }
        },
        Some(fragment_entry),
        &vertex_buffers(device),
        Some(HDR_FORMAT),
        Some(camera_depth_state(false)),
        wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            cull_mode: None,
            ..Default::default()
        },
        None,
        None,
        sample_count,
    )
}
