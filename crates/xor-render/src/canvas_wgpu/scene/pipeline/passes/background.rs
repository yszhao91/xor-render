//! 背景不写深度且使用Always；其clip内顶点z与相机约定无关。
use super::super::super::targets::{DEPTH_FORMAT, HDR_FORMAT};
use super::render_pipeline;

pub(in crate::canvas_wgpu::scene::pipeline) fn sky_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    background_pipeline(
        device,
        shader,
        layout,
        "Xor production HDR sky pipeline",
        "fs_sky",
        sample_count,
    )
}

pub(in crate::canvas_wgpu::scene::pipeline) fn background_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    fragment_entry: &str,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    render_pipeline(
        device,
        label,
        shader,
        layout,
        "vs_sky",
        Some(fragment_entry),
        &[],
        Some(HDR_FORMAT),
        Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        wgpu::PrimitiveState::default(),
        None,
        None,
        sample_count,
    )
}
