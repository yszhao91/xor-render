//! cfg(test)原production Shader/BG观察器；资源owner配票据活到真实submit/read完成。
use super::*;
pub(super) fn pipeline(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    body: String,
    entry: &str,
) -> wgpu::RenderPipeline {
    let s = &renderer.scene;
    let d = context.device();
    let source =
        crate::canvas_wgpu::scene::pipeline::shader_source(s.pipelines.storage_instances) + &body;
    let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E56 production source observer"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&s.pipelines.uniform_layout),
            Some(&s.pipelines.material_layout),
            Some(&s.pipelines.lighting_layout),
        ],
        immediate_size: 0,
    });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba32Uint,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
pub(super) fn read(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    extent: [u32; 2],
    label: &str,
) -> Vec<u32> {
    let s = &renderer.scene;
    let paired = s.materials.as_ref().unwrap().test_bindings_with_resources();
    let owners = &paired
        .iter()
        .find(|(g, _)| g == group)
        .expect("原实际BG配原lease")
        .1;
    let target = super::super::target_budget::support::texture(
        context.device(),
        wgpu::TextureFormat::Rgba32Uint,
        extent,
    );
    let view = target.create_view(&Default::default());
    let mut encoder = context.device().create_command_encoder(&Default::default());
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
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, s.uniform_bind_group.gpu(), &[s.view_uniforms.offset(0)]);
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(2, s.lighting_bindings_for_view(0), &[]);
        pass.draw(0..3, 0..1);
    }
    context.queue().submit([encoder.finish()]);
    let raw =
        super::super::target_budget::support::read(&target, 16, context.device(), context.queue());
    super::super::image::save(label, "u32le", &raw);
    let words = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect::<Vec<_>>();
    fixture::json(
        label,
        serde_json::json!({"extent":extent,"actual_words":words,
        "actual_original_bg_leases":owners.iter().map(|l|(l.id(),l.bytes())).collect::<Vec<_>>(),"source":"production assembled Shader and original BindGroup"}),
    );
    drop(paired);
    words
}
