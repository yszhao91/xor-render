//! 原Mask BG内64B与48B通过真实FS整数读取，CSM不丢原材质组。
use super::*;
pub(in crate::canvas_wgpu::scene::gpu_tests::cascaded_shadows) fn material(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let device = context.device();
    let scene = &renderer.scene;
    let draw = scene
        .mesh
        .instance_objects
        .iter()
        .position(|id| id.as_deref() == Some("csm-hidden-mask"))
        .unwrap();
    let batch = scene
        .mesh
        .batches
        .iter()
        .find(|b| b.instances.contains(&(draw as u32)))
        .unwrap();
    assert_eq!(
        batch.material.surface.alpha_mode,
        crate::production::RenderAlphaMode::Mask
    );
    let slot = if scene.pipelines.storage_instances {
        f::words(
            context,
            scene.instance_buffers.storage_buffers().unwrap()[2],
            &format!("{label}-mask-references"),
        )[draw * 4 + 3]
    } else {
        0
    };
    let group = scene
        .materials
        .as_ref()
        .unwrap()
        .bind_group(&batch.material_key);
    let label = &format!("{label}-mask-material64-sampling48");
    let source =
        crate::canvas_wgpu::scene::pipeline::shader_source(scene.pipelines.storage_instances)
            + &format!(
                r#"
@fragment fn csm_material_words(@builtin(position) p:vec4<f32>)->@location(0) vec4<u32> {{
    let column = u32(p.x);
    if column==0u {{return bitcast<vec4<u32>>(material_sampling.scale_01);}}
    if column==1u {{return bitcast<vec4<u32>>(material_sampling.scale_23);}}
    if column==2u {{return bitcast<vec4<u32>>(material_sampling.scale_4_pad);}}
    let material=load_material_slot({slot}u);
    if column==3u {{return bitcast<vec4<u32>>(material.base_color);}}
    if column==4u {{return bitcast<vec4<u32>>(material.emissive);}}
    if column==5u {{return bitcast<vec4<u32>>(material.pbr);}}
    return bitcast<vec4<u32>>(material.flags);
}}"#
            );
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("E58 actualMask Material64+48B probe"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[None, Some(&scene.pipelines.material_layout)],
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
            entry_point: Some("csm_material_words"),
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
    let texture = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::texture(
        device,
        format,
        [7, 1],
    );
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
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
    context.queue().submit([encoder.finish()]);
    let raw = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::read(
        &texture,
        16,
        device,
        context.queue(),
    );
    crate::canvas_wgpu::scene::gpu_tests::image::save(label, "u32le", &raw);
    let words = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect::<Vec<_>>();
    assert_eq!(&words[..10], &[1.0f32.to_bits(); 10]);
    assert_eq!(&words[10..12], &[0, 0]);
    assert_eq!(words[27], 0.5f32.to_bits(), "实际Material64原Mask阈值");
    f::json(
        label,
        serde_json::json!({"actual_words":words,"material_slot":slot,
        "source":"actual Mask BG binding0 Material64与binding7 Sampling48；无权限更改"}),
    );
}
