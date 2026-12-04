//! 独立仪表只接受固定方向数组，未使用Scene参数或天空逆矩阵。
use super::*;
use wgpu::util::DeviceExt;

pub(super) fn sample(
    context: &Arc<GpuContext>,
    source: &EnvironmentTextureBinding,
    queries: &[[f32; 4]],
) -> Vec<u8> {
    let device = context.device();
    assert_eq!(queries.len(), 10);
    let points = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("E63 independent f64 rays"),
        contents: bytemuck::cast_slice(queries),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E63 independent source Cube level0 reference"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
@group(0) @binding(0) var cube: texture_cube<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<uniform> rays: array<vec4<f32>,10>;
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let p=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(p[i],0.0,1.0);
}
@fragment fn sample_ray(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {
    let ray=rays[u32(p.x)];
    return vec4(textureSampleLevel(cube,filtering,ray.xyz,0.0).rgb*ray.w/64.0,1.0);
}
"#
            .into(),
        ),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("E63 source reference PSO"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("sample_ray"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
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
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("E63 independent query bindings"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&source.view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: points.as_entire_binding(),
            },
        ],
    });
    let output = super::super::super::target_budget::support::texture(
        device,
        wgpu::TextureFormat::Rgba16Float,
        [queries.len() as u32, 1],
    );
    let view = output.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("E63 independent reference sampling"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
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
    }
    context.queue().submit([encoder.finish()]);
    super::super::super::target_budget::support::read(&output, 8, device, context.queue())
}
