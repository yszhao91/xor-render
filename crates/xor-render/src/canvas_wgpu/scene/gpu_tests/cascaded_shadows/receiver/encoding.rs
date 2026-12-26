//! 同生产CSM函数实际采样受控array；输出f32原bits，未借CPU filter生成黄金。
use super::*;
pub(super) fn source(variant: &str) -> String {
    receiver_source(variant, false)
}
fn receiver_source(variant: &str, gather: bool) -> String {
    let mut source =
        crate::canvas_wgpu::scene::pipeline::test_cascade_shader_source(false, gather, true);
    if variant == "plane" {
        source.push_str(plane::PROBE);
    }
    source.push_str(r#"
@vertex fn receiver_probe_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(corners[index],0.0,1.0);
}
@fragment fn receiver_probe_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) f32 {
    let depths = array<f32,18>(0.0,1.0,7.0,8.0,9.0,10.0,11.0,18.0,19.0,20.0,21.0,28.0,29.0,30.0,31.0,35.0,40.0,41.0);
    let depth = depths[u32(pixel.x)];
"#);
    source.push_str(if variant == "normal-bias" {
        "let normal = vec3<f32>(1.0,0.0,0.0);\n"
    } else {
        "let normal = vec3<f32>(0.0,0.0,1.0);\n"
    });
    source.push_str(if variant == "outside" {
        "let world = vec3<f32>(2.0,0.0,depth);\n"
    } else {
        "let world = vec3<f32>(0.0,0.0,depth);\n"
    });
    source.push_str("return shadow_visibility(world,normal,vec3<f32>(0.0,0.0,1.0));\n}\n");
    source
}
pub(super) fn read(
    ctx: &Arc<GpuContext>,
    input: &resources::ReceiverInputs,
    variant: &str,
    label: &str,
) -> Vec<u32> {
    // 完整布局的 Gather 与精简布局逐字对照，然后仍由独立冻结参考值裁判。
    let single = read_variant(ctx, input, variant, label, &input.shader);
    let module = ctx
        .device()
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("四组深度纹素的实际接收路径"),
            source: wgpu::ShaderSource::Wgsl(receiver_source(variant, true).into()),
        });
    let grouped = read_variant(ctx, input, variant, &format!("{label}-gather"), &module);
    assert_eq!(grouped, single, "{variant} 两种取样布局不同");
    grouped
}

fn read_variant(
    ctx: &Arc<GpuContext>,
    input: &resources::ReceiverInputs,
    variant: &str,
    label: &str,
    shader: &wgpu::ShaderModule,
) -> Vec<u32> {
    let device = ctx.device();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&input.layouts[0]), None, Some(&input.layouts[1])],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("receiver_probe_vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(if variant == "plane" {
                "plane_read"
            } else {
                "receiver_probe_fragment"
            }),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::R32Float,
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
    let target = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::texture(
        device,
        wgpu::TextureFormat::R32Float,
        [18, 1],
    );
    let view = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let writer = (variant == "plane").then(|| plane::writer(device, shader));
    for layer in 0..input.texture.depth_or_array_layers() {
        let depth = input.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("受控深度常量层"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(if layer == 1 { 1.0 } else { 0.0 }),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(pipeline) = &writer {
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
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
        pass.set_bind_group(0, &input.groups[0], &[]);
        pass.set_bind_group(2, &input.groups[1], &[]);
        pass.draw(0..3, 0..1);
    }
    ctx.queue().submit([encoder.finish()]);
    let bytes = crate::canvas_wgpu::scene::gpu_tests::target_budget::support::read(
        &target,
        4,
        device,
        ctx.queue(),
    );
    crate::canvas_wgpu::scene::gpu_tests::image::save(label, "u32le", &bytes);
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}
