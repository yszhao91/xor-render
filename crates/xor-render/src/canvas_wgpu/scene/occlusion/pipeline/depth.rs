//! 同Scene位置函数/Shader/Viewport；这里只省略表面FS，不用bounds代理遮挡真实几何。
use super::ScenePipelineInputs;
use crate::canvas_wgpu::scene::{
    mesh::SceneVertex,
    pipeline::{passes::camera_depth_state, raster::primitive},
};

pub(super) fn pipelines(
    device: &wgpu::Device,
    scene: ScenePipelineInputs<'_>,
    draw: &wgpu::BindGroupLayout,
) -> [wgpu::RenderPipeline; 4] {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("HZB当前depth Raster布局"),
        bind_group_layouts: &[Some(scene.scene_layout), None, None, Some(draw)],
        immediate_size: 0,
    });
    std::array::from_fn(|index| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HZB真实Opaque种子深度"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: scene.shader,
                entry_point: Some("vs_seed_depth"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SceneVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &SceneVertex::ATTRIBUTES,
                }],
            },
            primitive: primitive(index & 1 != 0, index & 2 != 0),
            // M1使用主图相机Reverse-Z域；方向灯Shadow仍有独立标准深度域。
            depth_stencil: Some(camera_depth_state(true)),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        })
    })
}
