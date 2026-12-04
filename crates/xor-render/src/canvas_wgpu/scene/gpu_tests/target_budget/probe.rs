//! 独立FS读取真实生产view；输出先置非零，禁止用清除色冒充采样成功。
use super::*;

const SOURCE: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@vertex fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
    return vec4(p[index], 0.0, 1.0);
}
@fragment fn copy_hdr(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(source, vec2<i32>(p.xy), 0);
}
@fragment fn positive_sample(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    return 1.0 * textureSampleLevel(source, filtering, vec2<f32>(0.5), 0.0);
}
"#;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn draw(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::TextureView,
    extent: [u32; 2],
    sample: bool,
) -> wgpu::Texture {
    let format = wgpu::TextureFormat::Rgba16Float;
    let target = super::support::texture(device, format, extent);
    let view = target.create_view(&Default::default());
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("真实附件采样layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("真实附件采样group"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("独立真实附件读取Shader"),
        source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("真实附件采样pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("真实附件采样pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(if sample {
                "positive_sample"
            } else {
                "copy_hdr"
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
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
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("正权重实际附件读取"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 1.0,
                    g: 2.0,
                    b: 3.0,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
    drop(pass);
    target
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn black_bytes(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    let targets = renderer.scene.targets.as_ref().unwrap();
    let mut pool = FrameUploadPool::new(device, 65536, 8);
    let mut frame = pool.begin(device).unwrap();
    targets.retain_resources(&mut frame);
    let mut encoder = device.create_command_encoder(&Default::default());
    let outputs = [&targets.bloom_a, &targets.bloom_b]
        .map(|view| draw(device, &mut encoder, view, [3, 2], true));
    assert_eq!((frame.bytes, frame.copy_commands), (0, 0));
    frame.finish(&mut encoder);
    drop(frame);
    queue.submit([encoder.finish()]);
    outputs
        .into_iter()
        .flat_map(|output| super::support::read(&output, 8, device, queue))
        .collect()
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn assert_black(bytes: &[u8]) {
    assert!(!bytes.is_empty());
    for component in bytes.as_chunks::<2>().0 {
        assert_eq!(u16::from_le_bytes(*component), 0, "实际FS采样必须为透明+0");
    }
}
