//! 分簇深度程序只在目录有实际分段时进入候选。首次发布和追加共享同一描述。
use super::super::{passes, raster, ScenePipelines};
use super::{preparation::pipeline_layout, MainLayerFamily};

pub(super) fn append(
    device: &wgpu::Device,
    p: &ScenePipelines,
    f: &MainLayerFamily,
    basic: bool,
) -> wgpu::RenderPipeline {
    let draw = crate::canvas_wgpu::scene::visibility::raster::draw_layout(device);
    let layout = pipeline_layout(
        device,
        p,
        0,
        &f.material_layout,
        &f.lighting_layout,
        Some(&draw),
    );
    create(device, p, &f.shader, &layout, basic)
}

pub(super) fn create(
    device: &wgpu::Device,
    p: &ScenePipelines,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    basic: bool,
) -> wgpu::RenderPipeline {
    passes::render_pipeline(
        device,
        "Xor clustered opaque depth",
        shader,
        layout,
        "vs_scene_visible",
        Some("fs_cluster_depth"),
        &passes::surface_buffers(device, basic),
        Some(crate::canvas_wgpu::scene::targets::HDR_FORMAT),
        Some(passes::camera_depth_state(true)),
        raster::primitive(false, false),
        None,
        None,
        p.surface_sample_count(),
    )
}
