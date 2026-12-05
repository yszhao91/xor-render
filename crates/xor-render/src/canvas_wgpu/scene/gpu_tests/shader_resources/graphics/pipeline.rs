//! 浮点源采用非过滤sample type和Nearest sampler；Float32只作附件，不混入隐式Feature。
use xor_gpu::GpuContext;
use xor_xsl::shader_module::CompiledShaderModule;

pub(super) fn build(
    context: &GpuContext,
    program: &CompiledShaderModule,
    vertex: &str,
    fragment: &str,
) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let device = context.device();
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("真实2D/3D与NonFiltering sampler"),
        entries: &[
            super::super::fixture::sampled(
                0,
                wgpu::TextureViewDimension::D2,
                wgpu::ShaderStages::FRAGMENT,
            ),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                count: None,
            },
            super::super::fixture::sampled(
                2,
                wgpu::TextureViewDimension::D3,
                wgpu::ShaderStages::FRAGMENT,
            ),
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("资源门显式graphics layout"),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("真实Python/Native完整图形Module"),
        source: wgpu::ShaderSource::Wgsl(program.source().into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("资源门真实Vertex Fragment PSO"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(vertex),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    (pipeline, group)
}
