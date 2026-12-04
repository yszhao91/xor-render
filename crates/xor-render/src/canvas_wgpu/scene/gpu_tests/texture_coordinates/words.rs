//! 从原BG读完整208B为Rgba32Uint，整数标记不经float次正规数转换。
use super::*;
pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    let device = context.device();
    let scene = &renderer.scene;
    let source = super::super::super::pipeline::shader_source(scene.pipelines.storage_instances)
        + r#"
@fragment fn e64_sampling_words(@builtin(position) p:vec4<f32>)->@location(0) vec4<u32> {
    if u32(p.x)==0u {return bitcast<vec4<u32>>(material_sampling.scale_01);}
    if u32(p.x)==1u {return bitcast<vec4<u32>>(material_sampling.scale_23);}
    if u32(p.x)==2u { return bitcast<vec4<u32>>(material_sampling.scale_4_pad); }
    let index = u32(p.x)-3u; let row=material_sampling.coordinates[index/2u];
    if index%2u==0u { return vec4<u32>(bitcast<vec3<u32>>(row.row_x),row.tex_coord); }
    return vec4<u32>(bitcast<vec3<u32>>(row.row_y),row.normal_frame);
}"#;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E64 actual208B probe"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&scene.pipelines.uniform_layout),
            Some(&scene.pipelines.material_layout),
            Some(&scene.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    let format = wgpu::TextureFormat::Rgba32Uint;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_sky"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("e64_sampling_words"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let texture = super::super::target_budget::support::texture(device, format, [13, 1]);
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(
            0,
            scene.uniform_bind_group.gpu(),
            &[scene.view_uniforms.offset(0)],
        );
        pass.set_bind_group(
            1,
            {
                scene
                    .materials
                    .as_ref()
                    .unwrap()
                    .bind_group(&scene.mesh.batches[0].material_key)
            },
            &[],
        );
        pass.set_bind_group(2, scene.lighting_bindings_for_view(0), &[]);
        pass.draw(0..3, 0..1);
    }
    context.queue().submit([encoder.finish()]);
    let raw = super::super::target_budget::support::read(&texture, 16, device, context.queue());
    super::super::image::save(label, "u32le", &raw);
    raw.as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect::<Vec<_>>()
}
