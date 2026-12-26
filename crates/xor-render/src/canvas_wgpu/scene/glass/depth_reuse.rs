//! 在已有主深度上只回退透射样本。单个三角形覆盖整个 atlas，无新纹理或 CPU 回读。
use super::super::{pipeline::passes::camera_depth_state, targets::HDR_FORMAT};

pub(in crate::canvas_wgpu::scene) struct DepthReuse {
    pub(in crate::canvas_wgpu::scene) layout: wgpu::BindGroupLayout,
    pub(in crate::canvas_wgpu::scene) pipeline: wgpu::RenderPipeline,
}

fn source(samples: u32) -> String {
    let (kind, index, sample) = if samples == 1 {
        ("2d", "", "0i")
    } else {
        (
            "multisampled_2d",
            ", @builtin(sample_index) i: u32",
            "i32(i)",
        )
    };
    // 复用解析用的零深度顶点。全遮挡片元丢弃，不写颜色，不改其它样本。
    let vertex = include_str!("../surface_outputs/resolve_vertex.wgsl");
    format!(
        r#"{vertex}
@group(0) @binding(0) var surface: texture_{kind}<f32>;
@fragment fn open_transmission(@builtin(position) p: vec4<f32>{index}) -> @location(0) vec4<f32> {{
    if textureLoad(surface, vec2<i32>(p.xy), {sample}).w >= 0.0 {{ discard; }}
    return vec4<f32>(0.0);
}}
"#
    )
}

impl DepthReuse {
    pub(super) fn create(device: &wgpu::Device, samples: u32) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Xor transmission coverage from source roughness"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: samples > 1,
                },
                count: None,
            }],
        });
        let pso_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Xor selective depth reuse"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Xor per-sample transmission depth reset"),
            source: wgpu::ShaderSource::Wgsl(source(samples).into()),
        });
        // 反向深度清为远面 0。普通 GreaterEqual 会拒绝这次回退。
        let mut depth = camera_depth_state(true);
        depth.depth_compare = Some(wgpu::CompareFunction::Always);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Xor reopen transmitting samples"),
            layout: Some(&pso_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_resolve"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(depth),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("open_transmission"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::empty(),
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipeline }
    }
}
