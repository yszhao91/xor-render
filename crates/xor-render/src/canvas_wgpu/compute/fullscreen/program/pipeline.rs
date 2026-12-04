//! 唯一作者图形PSO工厂；Fullscreen与真VB/IB均从共同Stage和此描述符构造。
use super::super::{vertex, GraphicsProgramRequest};
use crate::canvas_wgpu::compute::{layout, layout::BindingLayout, program, ComputeError as E};
use xor_xsl::shader_module::SpecializedShaderStage;

pub(super) fn create(
    device: &wgpu::Device,
    vs: SpecializedShaderStage,
    fs: SpecializedShaderStage,
    bindings: &[BindingLayout],
    r: &GraphicsProgramRequest,
    format: wgpu::TextureFormat,
) -> Result<(Vec<wgpu::BindGroupLayout>, wgpu::RenderPipeline), E> {
    let vertex_entry = vs.entry().to_owned();
    let fragment_entry = fs.entry().to_owned();
    let vs_source = program::source::from_stage(vs)?;
    let fs_source = program::source::from_stage(fs)?;
    let layouts = layout::create(device, bindings);
    let refs = layouts.iter().map(Some).collect::<Vec<_>>();
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Xor author graphics layout"),
        bind_group_layouts: &refs,
        immediate_size: 0,
    });
    let vs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor author graphics VS"),
        source: vs_source,
    });
    let fs = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor author graphics FS"),
        source: fs_source,
    });
    let attributes = vertex::attributes(&r.vertex_layouts);
    let buffers = r
        .vertex_layouts
        .iter()
        .zip(&attributes)
        .map(|(l, a)| wgpu::VertexBufferLayout {
            array_stride: l.array_stride,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: a,
        })
        .collect::<Vec<_>>();
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor author graphics"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &vs,
            entry_point: Some(&vertex_entry),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: Default::default(),
        depth_stencil: r.depth.map(|d| wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(d.write_enabled),
            depth_compare: Some(d.compare.gpu()),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &fs,
            entry_point: Some(&fragment_entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Ok((layouts, pipeline))
}
