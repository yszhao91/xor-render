//! 背景不写深度。Reverse-Z的0只通过未覆盖/远平面样本，1保留原始全屏路径。
use super::super::super::targets::{DEPTH_FORMAT, HDR_FORMAT};
use super::render_pipeline;

pub(in crate::canvas_wgpu::scene::pipeline) fn sky_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    sample_count: u32,
    under: bool,
) -> wgpu::RenderPipeline {
    background_pipeline(
        device,
        shader,
        layout,
        "Xor production HDR sky pipeline",
        "fs_sky",
        sample_count,
        under,
    )
}

pub(in crate::canvas_wgpu::scene::pipeline) fn background_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &str,
    fragment_entry: &str,
    sample_count: u32,
    under: bool,
) -> wgpu::RenderPipeline {
    // 逐样本底色合成。颜色附件清成透明，Opaque/Mask 覆盖处 alpha 为 1。
    // 即使真正的远平面与背景同为深度 0，也保留已经写入的表面。
    let component = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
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
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        wgpu::PrimitiveState::default(),
        None,
        under.then_some(wgpu::BlendState {
            color: component,
            alpha: component,
        }),
        sample_count,
    )
}
