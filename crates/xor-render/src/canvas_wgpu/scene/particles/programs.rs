//! 首建四个实际PSO，沿原可选程序总预算，不按发射器创建程序。
use std::{num::NonZeroU64, sync::Arc};
pub(in crate::canvas_wgpu) struct ParticleProgramStage {
    pub(super) samples: u32,
}
pub(in crate::canvas_wgpu) struct PreparedParticlePrograms(pub(super) Arc<ParticlePrograms>);
pub(super) struct ParticlePrograms {
    pub simulate: wgpu::ComputePipeline,
    pub compact: wgpu::ComputePipeline,
    pub draw: wgpu::RenderPipeline,
    pub reactive: wgpu::RenderPipeline,
    pub simulation_layout: wgpu::BindGroupLayout,
    pub compact_layout: wgpu::BindGroupLayout,
    pub draw_layout: wgpu::BindGroupLayout,
}
impl ParticleProgramStage {
    pub(in crate::canvas_wgpu) fn pipeline_count(&self) -> u32 {
        4
    }
    pub(in crate::canvas_wgpu) fn prepare(self, device: &wgpu::Device) -> PreparedParticlePrograms {
        let simulation_layout = layout(
            device,
            &[(0, true, 64), (1, false, 64)],
            Some((2, 96)),
            false,
        );
        let compact_layout = layout(
            device,
            &[(0, true, 64), (1, false, 4), (2, false, 16)],
            None,
            false,
        );
        let draw_layout = layout(
            device,
            &[(0, true, 64), (1, true, 4)],
            Some((2, super::abi::VIEW_BYTES)),
            true,
        );
        let simulate = compute(
            device,
            &simulation_layout,
            include_str!("simulate.wgsl"),
            "simulate",
        );
        let compact = compute(
            device,
            &compact_layout,
            include_str!("compact.wgsl"),
            "compact",
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor actual particle billboard"),
            source: wgpu::ShaderSource::Wgsl(super::super::fog::source::particle_source().into()),
        });
        let draw = render(
            device,
            &draw_layout,
            &shader,
            "fs_particle",
            self.samples,
            false,
        );
        let reactive = render(
            device,
            &draw_layout,
            &shader,
            "fs_particle_reactive",
            self.samples,
            true,
        );
        PreparedParticlePrograms(Arc::new(ParticlePrograms {
            simulate,
            compact,
            draw,
            reactive,
            simulation_layout,
            compact_layout,
            draw_layout,
        }))
    }
}
fn layout(
    device: &wgpu::Device,
    storage: &[(u32, bool, u64)],
    uniform: Option<(u32, u64)>,
    draw: bool,
) -> wgpu::BindGroupLayout {
    let visibility = if draw {
        wgpu::ShaderStages::VERTEX_FRAGMENT
    } else {
        wgpu::ShaderStages::COMPUTE
    };
    let mut entries = storage
        .iter()
        .map(|&(binding, read_only, bytes)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: if draw {
                wgpu::ShaderStages::VERTEX
            } else {
                visibility
            },
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(bytes),
            },
            count: None,
        })
        .collect::<Vec<_>>();
    if let Some((binding, bytes)) = uniform {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: NonZeroU64::new(bytes),
            },
            count: None,
        });
    }
    if draw {
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Xor finite particle layout"),
        entries: &entries,
    })
}
fn compute(
    device: &wgpu::Device,
    group: &wgpu::BindGroupLayout,
    source: &str,
    entry: &str,
) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(entry),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(group)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}
fn render(
    device: &wgpu::Device,
    group: &wgpu::BindGroupLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
    samples: u32,
    reactive: bool,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(group)],
        immediate_size: 0,
    });
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let max = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Max,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_particle"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: if reactive {
                    wgpu::TextureFormat::R8Unorm
                } else {
                    wgpu::TextureFormat::Rgba16Float
                },
                blend: Some(wgpu::BlendState {
                    color: if reactive { max } else { add },
                    alpha: if reactive { max } else { add },
                }),
                write_mask: if reactive {
                    wgpu::ColorWrites::RED
                } else {
                    wgpu::ColorWrites::RED | wgpu::ColorWrites::GREEN | wgpu::ColorWrites::BLUE
                },
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
